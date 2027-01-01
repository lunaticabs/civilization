//! One transient memory per animal. No player or pack owns a hunt.
use super::super::*;
use super::{
    Brain, RetreatReason, State, Temperament,
    guard::Guard,
    pack,
    presence::{self, Presence},
};
use pack::{Social, Travel};
use sense::Target;

#[derive(Clone, Copy, Default, PartialEq)]
struct Memory {
    brain: Brain,
    social: Social,
    guard: Option<Guard>,
    focus: Option<(LevelRef, u128)>,
    path: Path,
}

const WOLF: AttachmentType<Memory> = AttachmentType {
    namespace: "civilization",
    name: "dire_wolf",
    default: Memory::default,
    copy_on_death: false,
    sync: false,
    codec: None,
};

fn existing(h: &mut dyn ServerHost, a: EntityRef) -> Option<Memory> {
    WOLF.get_existing(h.attachments(), Holder::Entity(a.id()))
        .ok()
        .flatten()
}

fn load(h: &mut dyn ServerHost, a: EntityRef, uuid: Option<u128>) -> Memory {
    existing(h, a).unwrap_or_else(|| {
        // The server assigns a save UUID here even to a newly spawned
        // solitary wolf. This cache disappears on unload along with WOLF.
        let mut wolf = Memory::default();
        wolf.brain.temperament = uuid
            .or_else(|| a.uuid(h))
            .map(Temperament::from_uuid)
            .unwrap_or_default();
        wolf
    })
}

// Project from the latest committed decision, including earlier decisions in
// this same tick. A new packmate may not have had its first turn yet.
pub(super) fn read_brain<T>(
    h: &mut dyn ServerHost,
    a: EntityRef,
    read: impl FnOnce(&Brain) -> T,
) -> Option<T> {
    WOLF.with_decoded(h.attachments(), Holder::Entity(a.id()), |memory| {
        memory.map(|m| read(&m.brain))
    })
    .ok()
    .flatten()
}

#[cfg(test)]
pub(super) fn seed_memory(h: &mut dyn ServerHost, wolf: EntityRef, brain: Brain) {
    WOLF.set(
        h.attachments(),
        Holder::Entity(wolf.id()),
        Memory {
            brain,
            ..Memory::default()
        },
    )
    .unwrap();
}

pub(super) fn record_hit(h: &mut dyn ServerHost, a: EntityRef, causing: u32, now: i64) {
    presence::invalidate(h, a);
    let mut wolf = load(h, a, None);
    wolf.brain.hit = Some((causing, now + mind::HURT_TICKS));
    let _ = WOLF.set(h.attachments(), Holder::Entity(a.id()), wolf);
}

pub(in crate::wildlife::behavior) fn frighten(h: &mut dyn ServerHost, a: EntityRef, until: i64) {
    presence::invalidate(h, a);
    let mut wolf = load(h, a, None);
    wolf.brain.body.frighten(until);
    wolf.brain.psyche.fear = 1.;
    wolf.guard = None;
    let _ = WOLF.set(h.attachments(), Holder::Entity(a.id()), wolf);
}

pub(in crate::wildlife::behavior) fn died(h: &mut dyn ServerHost, a: EntityRef) {
    presence::invalidate(h, a);
    let _ = pack::died(h, a);
}

pub(in crate::wildlife::behavior) fn between_decisions(
    h: &mut dyn ServerHost,
    a: EntityRef,
    now: i64,
) -> Option<()> {
    let guard = WOLF
        .with_decoded(h.attachments(), Holder::Entity(a.id()), |wolf| {
            let wolf = wolf?;
            let guard = wolf.guard?;
            (1..THINK_INTERVAL)
                .contains(&(now - wolf.brain.last_tick?))
                .then_some(guard)
        })
        .ok()??;
    let m = h.mob(a)?;
    if a.is_alive(h)? && m.no_ai(h) != Some(true) && m.ai_paused(h) != Some(true) {
        guard.tick(h, m);
    } else {
        presence::invalidate(h, a);
    }
    Some(())
}

pub(in crate::wildlife::behavior) fn tick(
    h: &mut dyn ServerHost,
    l: LevelRef,
    m: MobRef,
    now: i64,
) -> Option<()> {
    let a = m.entity();
    let me = Presence::own(h, l, m, now)?;
    let pos = a.position(h)?;
    let before = load(h, a, Some(me.uuid));
    let mut wolf = before;
    wolf.guard = None;
    let pack = wolf.social.observe(h, l, a, pos, now, me);
    wolf.social.react(&pack, a, pos, now, &wolf.brain, || {
        l.with_random(h, |rng| rng.next_int() as u16)
            .unwrap_or(u16::MAX)
    });
    let hp = m.living().health(h)? / m.living().max_health(h)?.max(1.);
    wolf.brain
        .body
        .injury(now, hp, a.hurt_time(h).unwrap_or_default() > 0);
    // Sample before changing targets. A leader resuming after its chunk
    // was paused rechecks sight, even when its old report has expired.
    let leading_flight = before.brain.leader_flight().filter(|_| pack.leads(a));
    let mut target = if leading_flight.is_some() {
        sense::visible_threat(h, l, a, pos, now)
    } else {
        sense::select(
            h,
            l,
            a,
            Wolf,
            pos,
            sense::Focus {
                body: &wolf.brain.body,
                locked: wolf.brain.engaged(),
                report: pack.alert(),
            },
            now,
        )
    };
    let focus = target.as_ref().map(|t| (l, t.player.uuid()));
    let id = target.as_ref().map(|t| t.player.entity().id());
    let changed = focus != before.focus || id != before.brain.body.target;
    if changed {
        wolf.focus = focus;
        wolf.brain.reset_target(id);
    }
    let brain = &mut wolf.brain;
    let mut empty = Surroundings {
        now,
        ..Default::default()
    };
    let hazard = if let Some(t) = &mut target {
        t.scene.baby = !me.adult;
        t.scene.regroup = wolf.social.regrouping(now);
        t.scene.peaceful = l.difficulty(h) == Some("peaceful");
        t.scene.night = (11000..23500).contains(&l.day_time(h)?.rem_euclid(24000));
        if !t.scene.baby && !t.scene.peaceful {
            calls::warn(h, l, a, Wolf, now, pos, t.scene.d);
        }
        if leading_flight.is_none() {
            pack.assess(a, pos, t);
        }
        // Hearsay never becomes a personal sighting. A hidden player's
        // live position cannot be used for navigation or damage.
        if !t.scene.visible {
            t.at = brain
                .last_seen
                .filter(|_| brain.attempt.is_some())
                .or(t.scene.wolves.report)
                .or(brain.last_seen)
                .unwrap_or(pos);
            t.scene.d = distance(pos, t.at);
        }
        let angry = now < brain.body.hurt_until;
        let fire = fire(h, l, pos, t.at, angry, false).or_else(|| held_fire(t.at, t.flame, angry));
        brain.observe(&t.scene, pos, t.at);
        fire
    } else {
        fire(h, l, pos, pos, false, false)
    };
    let s = target.as_mut().map(|t| &mut t.scene).unwrap_or(&mut empty);
    s.wolves.follow = wolf.social.following();
    s.wolves.leading_flight = leading_flight;
    brain.step(s, hazard.is_some(), || {
        l.with_random(h, |rng| rng.next_int() as u32)
    });
    let catching_up =
        s.wolves.follow && brain.state.retreating() && (!s.visible || s.d >= mind::SAFE_GAP);
    if brain.leader_flight().is_some() && !s.wolves.follow {
        wolf.social.fleeing(now);
    }
    let entering = changed || brain.state != before.brain.state;
    if entering {
        m.stop(h);
        wolf.path = Path::default();
    }
    if entering || target.is_some() {
        m.set_aggressive(h, matches!(brain.state, State::Attack(_)));
    }
    if let Some((source, depth)) = hazard {
        movement::avoid_fire(
            h,
            m,
            pos,
            brain.last_seen.unwrap_or(pos),
            None,
            source,
            depth,
        );
    } else if brain.state == State::Idle || catching_up {
        let travel = if !catching_up && (brain.psyche.reluctant() || now < brain.retreat_until) {
            Travel::Wait(None)
        } else {
            pack.travel(h, a, pos, wolf.social)
        };
        match travel {
            Travel::Roam => movement::wander(h, m, pos, now + i64::from(a.id())),
            Travel::Wait(look) => {
                if m.is_done(h) == Some(false) {
                    m.stop(h);
                }
                if let Some(at) = look {
                    m.look_at(h, at);
                }
            }
            Travel::Walk(goal, speed) => {
                let threat = target
                    .as_ref()
                    .filter(|t| t.scene.visible)
                    .map(|t| (t.at, catching_up || brain.body.must_flee(&t.scene)));
                wolf.path
                    .walk(h, m, pack::waypoint(pos, goal, threat), speed, now);
            }
        }
    } else if let Some(t) = &target {
        wolf.act(h, m, pos, t, entering);
        if let Some(guard) = wolf.guard {
            guard.tick(h, m);
        }
    }
    if before != wolf {
        WOLF.set(h.attachments(), Holder::Entity(a.id()), wolf)
            .ok()?;
    }
    Some(())
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Path {
    request: Option<(Point, i64)>,
    failures: u8,
}

impl Path {
    fn walk(&mut self, h: &mut dyn ServerHost, m: MobRef, goal: Point, speed: f64, now: i64) {
        if let Some((old, at)) = self.request
            && (now - at < 10
                || (distance(goal, old) < 2.
                    && (m.is_done(h) == Some(false) || self.failures >= 2 && now - at < 40)))
        {
            return;
        }
        self.request = Some((goal, now));
        self.failures = if m.move_to(h, goal, speed) {
            0
        } else {
            self.failures.saturating_add(1)
        };
    }
}

impl Memory {
    fn act(
        &mut self,
        h: &mut dyn ServerHost,
        m: MobRef,
        pos: Point,
        target: &Target,
        entering: bool,
    ) {
        let a = m.entity();
        let s = &target.scene;
        let brain = &mut self.brain;
        let Some(at) = brain.last_seen.or(s.wolves.report) else {
            m.stop(h);
            return;
        };
        let direction = movement::bearing(pos, at);
        if brain.guarding(s) {
            self.guard = Some(Guard::watch(
                target.player.entity().eye_position(h).unwrap_or(at),
            ));
        }
        match brain.state {
            State::Idle => {}
            State::Watch { .. } => {
                m.stop(h);
            }
            State::Shadow if !s.visible => {
                if let Some(fix) = s.wolves.report
                    && distance(pos, fix) > 4.
                {
                    self.path.walk(h, m, fix, 0.9, s.now);
                    m.look_at(h, fix);
                } else {
                    m.stop(h);
                }
            }
            State::Shadow => {
                let (radius, goal) = s.wolves.probe_goal(pos, at, brain.side);
                if s.d < radius
                    && let Some(guard) = &mut self.guard
                {
                    m.stop(h);
                    guard.back_off(h, a, pos, radius);
                } else if distance(pos, goal) <= 1.15
                    || self
                        .guard
                        .as_mut()
                        .is_some_and(|g| g.sidestep(h, a, pos, goal))
                {
                    m.stop(h);
                } else {
                    self.path.walk(
                        h,
                        m,
                        goal,
                        0.7 + 0.25 * f64::from(brain.psyche.interest),
                        s.now,
                    );
                }
            }
            State::Search { until } => {
                if distance(pos, at) > 1.5 {
                    self.path.walk(h, m, at, 1., s.now);
                } else {
                    m.stop(h);
                    let side = if ((until - s.now) / 10) % 2 == 0 {
                        1.
                    } else {
                        -1.
                    };
                    m.look_at(h, [at[0] + side * 3., at[1] + 1., at[2]]);
                }
            }
            State::Attack(_) => {
                let close = s.d < movement::reach(Wolf);
                if (entering || close) && movement::turn_for_attack(h, m, direction, close) {
                    return;
                }
                m.look_at(h, at);
                if movement::contact(h, a, Wolf, target, &mut brain.body) {
                    brain.landed_bite(s.now);
                    m.set_aggressive(h, false);
                    m.stop(h);
                    self.path = Path::default();
                    return;
                }
                if !close {
                    let speed =
                        1.18 + 0.2 * f64::from(brain.psyche.aggression - brain.psyche.fatigue);
                    if m.move_to(h, at, speed) {
                        self.path.failures = 0;
                    } else if s.now >= brain.body.hurt_until || a.on_ground(h) != Some(false) {
                        // A hit can keep the wolf airborne across two decisions.
                        // Ground navigation can only assess that route after landing.
                        self.path.failures = self.path.failures.saturating_add(1);
                    }
                }
            }
            State::Retreat(reason) => {
                if let Some(guard) = &mut self.guard {
                    m.stop(h);
                    // Briefly yield ground even beyond the ordinary calm gap.
                    let gap = if reason == RetreatReason::Flinch {
                        mind::SAFE_GAP
                    } else {
                        brain.psyche.gap()
                    };
                    guard.back_off(h, a, pos, gap);
                } else if s.wolves.leading_flight.is_some()
                    || distance(pos, at) < brain.psyche.gap()
                {
                    let fear = f64::from(brain.psyche.fear);
                    let goal = offset(pos, at, 6. + 4. * fear);
                    let exit = movement::escape_route(h, a, pos, goal);
                    m.move_to(h, exit, 1.12 + 0.44 * fear);
                } else {
                    m.stop(h);
                    m.look_at(h, at);
                }
            }
        }
        if self.path.failures >= 2 {
            self.guard = None;
            brain.state = brain.withdraw(s.now, false);
            m.set_aggressive(h, false);
            m.stop(h);
            self.path = Path::default();
        }
    }
}

fn held_fire(at: Point, flame: bool, angry: bool) -> Option<(Point, f64)> {
    (flame && !angry).then_some((at, 1.))
}

#[test]
fn the_first_decision_uses_the_known_uuid_and_later_hits_keep_the_same_temperament() {
    let mut h = mod_api::testing::FakeHost::new();
    let wolf = EntityRef::new(WorldEpoch::new(1), 5);
    let id = crate::test_world::BOB;
    let first = load(&mut h, wolf, Some(id));
    let traits = Temperament::from_uuid(id);
    assert_eq!(first.brain.temperament, traits);
    seed_memory(&mut h, wolf, first.brain);
    record_hit(&mut h, wolf, 17, 30);
    let current = load(&mut h, wolf, None);
    assert_eq!(current.brain.temperament, traits);
    assert_eq!(current.brain.hit, Some((17, 30 + mind::HURT_TICKS)));
    assert!(between_decisions(&mut h, wolf, 31).is_none());
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::test_world::{ALICE, TestWorld};

    #[test]
    fn crafted_torch_drives_a_wolf_away_only_while_lit_and_in_range() {
        let mut w = TestWorld::new(214);
        w.join(ALICE);
        let torch = crate::paleo::lighting::TORCH;
        w.give(ALICE, 0, "civilization:firewood", 1);
        w.give(ALICE, 1, "minecraft:stick", 1);
        w.give(ALICE, 2, "minecraft:stick", 1);
        w.give(ALICE, 3, "civilization:fiber_cord", 1);
        w.fill(ALICE, "craft", torch).unwrap();
        let slot = w.craft_torch(ALICE).unwrap();
        assert!(w.mastered(ALICE, "skill.light"));
        let hazard = |w: &TestWorld, d, angry| {
            let item = w.slot(ALICE, slot).unwrap();
            let flame =
                sense::in_flame_range(d) && crate::paleo::flame_at(&w.host, item, || Some(w.now));
            held_fire([d, 0., 0.], flame, angry)
        };
        assert_eq!(hazard(&w, 5., false), None);
        w.light_torch(ALICE, slot);
        w.advance(2399);
        w.reload();
        assert_eq!(hazard(&w, 5.5, false), None);
        assert_eq!(hazard(&w, 5., true), None);
        let danger = hazard(&w, 5., false);
        let mut wolf = Brain::default();
        wolf.reset_target(Some(1));
        wolf.body.injury(w.now, 1., false);
        let scene = Surroundings {
            now: w.now,
            d: 5.,
            visible: true,
            night: true,
            ..Default::default()
        };
        wolf.step(&scene, danger.is_some(), || Some(w.roll()));
        assert_eq!(wolf.state, State::Retreat(RetreatReason::Fire));
        let (source, _) = danger.unwrap();
        let goal = movement::escape_from_fire([0.; 3], source, None);
        assert!(distance(goal, source) > scene.d);
        w.advance(1);
        assert_eq!(hazard(&w, 5., false), None);
    }
}
