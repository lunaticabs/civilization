//! A pack exists independently of a hunt or even a player. Only the leader
//! chooses a roaming direction. Followers steer with the ordinary navigator.
use super::super::*;
use super::runtime;
mod response;
mod roster;
use super::{Brain, RetreatReason, State, presence::Presence};
pub(crate) use response::{damage, resolve_hits};
pub(super) use roster::died;

const LIMIT: usize = 5;
const GATHER: f64 = 6.5;
const ARRIVE: f64 = 4.5;
const SPACE: f64 = 2.25;
const REGROUP_TICKS: i64 = 120;

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Social {
    next_scan: i64,
    apart_since: Option<i64>,
    flight: Option<Flight>,
}

// Reuse a single draw throughout a leader's flight. Seeing more wolves
// run can change the decision, sampling the same scene again cannot.
#[derive(Clone, Copy, PartialEq)]
struct Flight {
    leader: u32,
    roll: u16,
    following: bool,
    last: i64,
}

#[derive(Clone, Copy)]
struct Member {
    wolf: EntityRef,
    pos: Point,
    adult: bool,
    flight: Option<RetreatReason>,
    news: Option<News>,
}

impl Member {
    fn listen(&mut self, h: &mut dyn ServerHost, pos: Point, now: i64, leader: bool) {
        if distance(pos, self.pos) <= 14. {
            let (flight, news) = runtime::read_brain(h, self.wolf, |brain| {
                (brain.reported_flight(now), News::from_brain(brain, now))
            })
            .unwrap_or_default();
            self.flight = flight;
            self.news = Some(news);
        } else if leader {
            // A distant leader can still pull the pack into flight. Never
            // relay a distant sighting or attack through that exception.
            self.flight =
                runtime::read_brain(h, self.wolf, |brain| brain.reported_flight(now)).flatten();
        }
    }
}

// A wolf can only broadcast its own observation. In particular a received
// location never becomes a new sighting or gets a new timestamp.
#[derive(Clone, Copy, Default)]
struct News {
    target: Option<u32>,
    sight: Option<(i64, Point)>,
    hit: Option<(u32, i64)>,
    state: State,
    impaired: bool,
}

impl News {
    fn from_brain(b: &Brain, now: i64) -> Self {
        let active = matches!(
            b.state,
            State::Watch { .. } | State::Shadow | State::Search { .. } | State::Attack(_)
        );
        Self {
            target: b.body.target,
            sight: b
                .last_seen
                .filter(|_| active && (0..20).contains(&(now - b.observed_at)))
                .map(|p| (b.observed_at, p)),
            hit: b.hit.filter(|(id, until)| *id != 0 && *until > now),
            state: b.state,
            impaired: b.body.injured() || b.body.afraid(now) || b.psyche.reluctant(),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(in crate::wildlife::behavior) struct Signals {
    pub follow: bool,
    pub(super) leading_flight: Option<RetreatReason>,
    pub report: Option<Point>,
    pub hit_until: i64,
    pub advancing: usize,
    pub retreating: usize,
    pub impaired: usize,
    pub wounded: Option<Point>,
    pub side: i8,
}

impl Signals {
    pub fn hit(&self, now: i64) -> bool {
        self.hit_until > now
    }

    // Steer the ordinary probe toward the space ahead of a wounded
    // neighbour. No wolf is selected as a guard.
    pub fn probe_goal(&self, pos: Point, at: Point, side: i8) -> (f64, Point) {
        let radius = if side == 0 { 5.25 } else { 6. };
        let goal = movement::flank(pos, at, radius, 4. * f64::from(side));
        if let Some(mate) = self.wounded {
            let r = (distance(at, mate) - 1.5).clamp(2.5, 5.);
            let between = movement::flank(mate, at, r, 0.);
            let goal = std::array::from_fn(|i| (goal[i] + 2. * between[i]) / 3.);
            return (r, goal);
        }
        (radius, goal)
    }
}

#[derive(Default)]
pub(super) struct Pack {
    members: [Option<Member>; LIMIT],
}

impl Pack {
    fn present(&self) -> impl Iterator<Item = &Member> {
        self.members.iter().flatten()
    }

    fn leader(&self) -> Option<&Member> {
        self.present().find(|m| m.adult)
    }

    pub fn leads(&self, wolf: EntityRef) -> bool {
        self.leader().is_some_and(|head| head.wolf == wolf)
    }

    pub fn alert(&self) -> Option<u32> {
        self.present()
            .filter_map(|m| m.news?.hit)
            .max_by_key(|(_, until)| *until)
            .map(|(id, _)| id)
            .or_else(|| {
                self.present()
                    .filter_map(|m| {
                        let news = m.news?;
                        Some((news.target?, news.sight?.0))
                    })
                    .max_by_key(|(_, when)| *when)
                    .map(|(id, _)| id)
            })
    }

    pub fn assess(&self, a: EntityRef, pos: Point, t: &mut sense::Target) {
        let s = &mut t.scene;
        if s.peaceful {
            return;
        }
        let player = t.player.entity().id();
        let mut newest = None;
        let mut center = [0.; 3];
        let signals = &mut s.wolves;
        for mate in self.present().filter(|m| m.wolf != a) {
            let Some(news) = mate.news else { continue };
            if let Some((id, until)) = news.hit
                && id == player
            {
                signals.hit_until = signals.hit_until.max(until);
            }
            if news.target == Some(player) {
                if let Some((tick, at)) = news.sight
                    && newest.is_none_or(|old| tick > old)
                {
                    newest = Some(tick);
                    signals.report = Some(at);
                }
                signals.advancing +=
                    usize::from(matches!(news.state, State::Attack(_)) && !news.impaired);
                signals.retreating += usize::from(news.state.retreating());
            }
            if news.impaired {
                signals.impaired += 1;
                if news.hit.is_some_and(|(id, _)| id == player)
                    && signals
                        .wounded
                        .is_none_or(|p| distance(p, pos) > distance(mate.pos, pos))
                {
                    signals.wounded = Some(mate.pos);
                }
            } else if mate.adult
                && distance(pos, mate.pos) <= 12.
                && !(matches!(
                    news.state,
                    State::Attack(_) | State::Shadow | State::Search { .. }
                ) && news.target != Some(player))
            {
                s.pack += 1;
                center[0] += mate.pos[0] - pos[0];
                center[2] += mate.pos[2] - pos[2];
            }
        }
        // Spread away from the local centre. The middle wolf can approach
        // straight ahead. Everyone remains free to commit to an attack.
        if s.visible && s.pack > 0 {
            let [x, _, z] = movement::bearing(t.at, pos);
            let across = (x * center[2] - z * center[0]) / s.pack as f64;
            if across.abs() > 0.4 {
                signals.side = across.signum() as i8;
            }
        }
    }

    pub fn travel(&self, h: &dyn Host, a: EntityRef, pos: Point, social: Social) -> Travel {
        let Some(leader) = self.leader() else {
            return Travel::Roam;
        };
        if leader.wolf == a {
            if social.apart_since.is_some() {
                let last = self
                    .present()
                    .max_by(|x, y| distance(pos, x.pos).total_cmp(&distance(pos, y.pos)));
                return Travel::Wait(last.map(|m| m.pos));
            }
            return Travel::Roam;
        }
        let nearest = self
            .present()
            .filter(|m| m.wolf != a)
            .min_by(|x, y| distance(pos, x.pos).total_cmp(&distance(pos, y.pos)));
        if let Some(other) = nearest
            && distance(pos, other.pos) < SPACE
        {
            // Resolve an exact overlap in opposite directions.
            let step = if pos == other.pos && a.id() < other.wolf.id() {
                -3.
            } else {
                3.
            };
            return Travel::Walk(offset(pos, other.pos, step), 0.75);
        }
        let gap = distance(pos, leader.pos);
        if (social.apart_since.is_none() && !social.following()) || gap <= ARRIVE {
            return Travel::Wait(None);
        }
        let velocity = leader.wolf.velocity(h).unwrap_or_default();
        Travel::Walk(
            trail(pos, leader.pos, velocity),
            if social.following() {
                1.4
            } else if gap > 10. {
                1.18
            } else {
                0.9
            },
        )
    }
}

impl Social {
    pub fn observe(
        &mut self,
        h: &mut dyn ServerHost,
        l: LevelRef,
        a: EntityRef,
        pos: Point,
        now: i64,
        me: Presence,
    ) -> Pack {
        let mut pack = Pack::default();
        if let Some(ids) = roster::members(h, l, a, pos, now, &mut self.next_scan) {
            let mut has_leader = false;
            for (slot, &id) in pack.members.iter_mut().zip(ids.iter()) {
                let (wolf, at, adult) = if id == me.uuid {
                    (a, pos, me.adult)
                } else {
                    let Some((wolf, status)) = Presence::resolve(h, l, id, now) else {
                        continue;
                    };
                    let Some(at) = wolf.position(h) else { continue };
                    (wolf, at, status.adult)
                };
                let mut member = Member {
                    wolf,
                    pos: at,
                    adult,
                    flight: None,
                    news: None,
                };
                if wolf != a {
                    member.listen(h, pos, now, adult && !has_leader);
                }
                has_leader |= adult;
                *slot = Some(member);
            }
        }
        let widest = pack.leader().map_or(0., |head| {
            pack.present()
                .map(|m| distance(head.pos, m.pos))
                .fold(0., f64::max)
        });
        self.update(now, widest);
        pack
    }

    pub fn following(&self) -> bool {
        self.flight.is_some_and(|f| f.following)
    }

    pub fn react(
        &mut self,
        pack: &Pack,
        a: EntityRef,
        pos: Point,
        now: i64,
        brain: &Brain,
        draw: impl FnOnce() -> u16,
    ) {
        let Some(head) = pack.leader().filter(|m| m.wolf != a) else {
            self.flight = None;
            return;
        };
        let leader = head.wolf.id();
        let gap = distance(head.pos, pos);
        self.flight = self.flight.filter(|f| f.leader == leader);
        if head.flight.is_some_and(RetreatReason::starts_flight) {
            let others = pack
                .present()
                .filter(|m| {
                    m.wolf != head.wolf && m.wolf != a && m.news.is_some() && m.flight.is_some()
                })
                .count();
            let f = self.flight.get_or_insert_with(|| Flight {
                leader,
                roll: draw(),
                following: false,
                last: now,
            });
            f.last = now;
            let score = 3. + others.min(2) as f32 + 2. * (brain.temperament.conformity - 0.5);
            f.following = f.following || gap >= GATHER || super::psyche::accepts(score, f.roll);
        } else if let Some(f) = &mut self.flight {
            // Remember a retreat through the last charge. Once the leader
            // settles, use the normal reunion radius and a bounded wait.
            if matches!(brain.state, State::Attack(_)) && f.following {
                f.last = now;
            } else if !f.following || gap <= ARRIVE || now - f.last >= REGROUP_TICKS {
                self.flight = None;
            }
        }
    }

    fn update(&mut self, now: i64, widest: f64) {
        if widest <= ARRIVE {
            self.apart_since = None;
        } else if widest >= GATHER {
            self.apart_since.get_or_insert(now);
        }
    }

    pub fn fleeing(&mut self, now: i64) {
        // Time spent escaping fire or an alarm cannot use up the calm
        // interval in which the pack gets to assemble before a new hunt.
        if self.apart_since.is_some() {
            self.apart_since = Some(now);
        }
    }

    // A stranded packmate must not disable hunting indefinitely.
    pub fn regrouping(&self, now: i64) -> bool {
        self.apart_since.is_some_and(|at| now - at < REGROUP_TICKS)
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Travel {
    Roam,
    Wait(Option<Point>),
    Walk(Point, f64),
}

fn trail(pos: Point, leader: Point, velocity: Point) -> Point {
    // Leave room around the leader and anticipate at most 1.5 blocks of motion.
    let mut goal = offset(leader, pos, -2.5);
    let lookahead = 6_f64.min(1.5 / velocity[0].hypot(velocity[2]).max(0.01));
    goal[0] += velocity[0] * lookahead;
    goal[2] += velocity[2] * lookahead;
    goal
}

// Choose the safe route to the actual destination before shortening it
// to one navigation request. A short waypoint might be inside the danger
// zone even though the leader is safely on the other side.
pub(super) fn waypoint(pos: Point, goal: Point, threat: Option<(Point, bool)>) -> Point {
    let via = match threat {
        Some((player, avoiding)) => skirt(pos, goal, player, avoiding),
        None => goal,
    };
    if (pos[0] - via[0]).hypot(pos[2] - via[2]) > 15. {
        offset(pos, via, -12.)
    } else {
        via
    }
}

// Leave a block of margin on the way home. Crossing back into the
// flight radius would keep a badly hurt wolf cycling in and out of panic.
fn skirt(pos: Point, mut goal: Point, player: Point, avoiding: bool) -> Point {
    let clearance = if avoiding { mind::SAFE_GAP + 1. } else { 7. };
    let gap = (goal[0] - player[0]).hypot(goal[2] - player[2]);
    if avoiding && gap < clearance {
        // If the leader is still fighting, wait outside the danger zone.
        goal = offset(goal, player, clearance + 1. - gap);
    }
    let [x, _, z] = movement::bearing(pos, goal);
    let dx = player[0] - pos[0];
    let dz = player[2] - pos[2];
    let along = (dx * x + dz * z).clamp(0., (goal[0] - pos[0]).hypot(goal[2] - pos[2]));
    if along == 0. || (dx - along * x).hypot(dz - along * z) >= clearance {
        return goal;
    }
    let side = if x * dz - z * dx >= 0. { -1. } else { 1. };
    let mut waypoint = movement::flank(pos, player, clearance + 2., 5. * side);
    waypoint[1] = pos[1];
    waypoint
}

#[cfg(test)]
mod tests {
    use super::*;

    fn member(id: u32, adult: bool) -> Member {
        Member {
            wolf: EntityRef::new(WorldEpoch::new(1), id),
            pos: [id as f64, 0., 0.],
            adult,
            flight: None,
            news: None,
        }
    }

    #[test]
    fn a_single_flight_draw_is_reused_as_the_pack_pulls_away() {
        let me = member(2, true);
        let brain = Brain::default();
        let mut pack = Pack::default();
        let mut head = member(1, true);
        head.flight = Some(RetreatReason::Injury);
        pack.members[0] = Some(head);
        pack.members[1] = Some(me);
        let mut social = Social::default();
        social.react(&pack, me.wolf, me.pos, 10, &brain, || u16::MAX);
        assert!(!social.following());
        social.react(&pack, me.wolf, me.pos, 15, &brain, || unreachable!());
        assert!(!social.following());
        head.pos[0] = me.pos[0] + GATHER;
        pack.members[0] = Some(head);
        social.react(&pack, me.wolf, me.pos, 20, &brain, || unreachable!());
        assert!(social.following());
        head.flight = None;
        pack.members[0] = Some(head);
        social.react(&pack, me.wolf, me.pos, 25, &brain, || unreachable!());
        assert!(social.following());
        head.pos[0] = me.pos[0] + ARRIVE;
        pack.members[0] = Some(head);
        social.react(&pack, me.wolf, me.pos, 30, &brain, || unreachable!());
        assert!(!social.following());
    }

    #[test]
    fn conformity_changes_the_same_roll_only_for_an_actual_leader_alarm() {
        let me = member(2, true);
        let mut pack = Pack::default();
        let mut head = member(1, true);
        pack.members[1] = Some(me);
        for (conformity, follows) in [(0.49, false), (0.51, true)] {
            let mut brain = Brain::default();
            brain.temperament.conformity = conformity;
            let mut social = Social::default();
            head.flight = Some(RetreatReason::Follow);
            pack.members[0] = Some(head);
            social.react(&pack, me.wolf, me.pos, 5, &brain, || unreachable!());
            assert!(!social.following());
            head.flight = Some(RetreatReason::Fire);
            pack.members[0] = Some(head);
            social.react(&pack, me.wolf, me.pos, 10, &brain, || 58254);
            assert_eq!(social.following(), follows);
            head.pos[0] = me.pos[0] + GATHER;
            pack.members[0] = Some(head);
            social.react(&pack, me.wolf, me.pos, 15, &brain, || unreachable!());
            assert!(social.following());
            head.pos[0] = 1.;
        }
    }

    #[test]
    fn only_a_fleeing_leader_can_start_a_wave_and_nearby_flight_adds_weight() {
        let me = member(2, true);
        let brain = Brain::default();
        let mut pack = Pack::default();
        let mut head = member(1, true);
        let mut mate = member(3, true);
        pack.members[0] = Some(head);
        pack.members[1] = Some(me);
        mate.news = Some(News::default());
        mate.flight = Some(RetreatReason::Follow);
        pack.members[2] = Some(mate);
        let mut social = Social::default();
        social.react(&pack, me.wolf, me.pos, 0, &brain, || unreachable!());
        assert!(!social.following());

        head.flight = Some(RetreatReason::Injury);
        pack.members[0] = Some(head);
        pack.members[2] = None;
        social.react(&pack, me.wolf, me.pos, 5, &brain, || 60000);
        assert!(!social.following());
        pack.members[2] = Some(mate);
        social.react(&pack, me.wolf, me.pos, 10, &brain, || unreachable!());
        assert!(social.following());
        pack.members[0] = None;
        social.react(&pack, me.wolf, me.pos, 15, &brain, || unreachable!());
        assert!(!social.following());
    }

    #[test]
    fn a_charge_remembers_the_signal_until_it_ends_but_a_blocked_path_times_out() {
        let me = member(2, true);
        let brain = Brain::default();
        let mut pack = Pack::default();
        let mut head = member(1, true);
        head.flight = Some(RetreatReason::Injury);
        pack.members[0] = Some(head);
        pack.members[1] = Some(me);
        let mut social = Social::default();
        let charging = Brain {
            state: State::Attack(super::super::Motive::Hunt),
            ..brain
        };
        social.react(&pack, me.wolf, me.pos, 0, &charging, || 58253);
        assert!(social.following());
        head.flight = None;
        pack.members[0] = Some(head);
        social.react(&pack, me.wolf, me.pos, 50, &charging, || unreachable!());
        assert!(social.following());
        head.pos[0] += 15.;
        pack.members[0] = Some(head);
        social.react(&pack, me.wolf, me.pos, 55, &brain, || unreachable!());
        assert!(social.following());
        social.react(
            &pack,
            me.wolf,
            me.pos,
            50 + REGROUP_TICKS,
            &brain,
            || unreachable!(),
        );
        assert!(!social.following());
    }

    #[test]
    fn sightings_expire_and_hearsay_cannot_renew_them() {
        let mut scout = Brain::default();
        scout.reset_target(Some(10));
        scout.state = State::Watch { until: 15 };
        let pos = [0., 0., 9.];
        scout.observe(
            &Surroundings {
                now: 5,
                visible: true,
                ..Default::default()
            },
            [0.; 3],
            pos,
        );
        assert_eq!(News::from_brain(&scout, 24).sight, Some((5, pos)));
        assert_eq!(News::from_brain(&scout, 25).sight, None);
        let mut receiver = Brain::default();
        receiver.reset_target(Some(10));
        receiver.state = State::Shadow;
        let mut s = Surroundings {
            now: 10,
            ..Default::default()
        };
        s.wolves.report = Some(pos);
        receiver.observe(&s, [0.; 3], pos);
        assert_eq!(News::from_brain(&receiver, 10).sight, None);
    }

    #[test]
    fn a_wound_bends_the_normal_flank_towards_the_exposed_packmate() {
        let mut signals = Signals::default();
        let pos = [0., 0., 10.];
        let player = [0.; 3];
        let (_, flank) = signals.probe_goal(pos, player, 1);
        let mate = [-4., 0., 10.];
        signals.wounded = Some(mate);
        let (r, guard) = signals.probe_goal(pos, player, 1);
        assert!(guard[0] < flank[0] && guard[2] < mate[2]);
        assert!(r >= 2.5 && distance(guard, player) > 2.5);
        assert_ne!(guard, signals.probe_goal(pos, player, -1).1);
    }

    #[test]
    fn use_roster_order_not_runtime_numbers_or_the_nearest_wolf() {
        let mut pack = Pack::default();
        pack.members[0] = Some(member(30, true));
        pack.members[1] = Some(member(1, false));
        pack.members[2] = Some(member(2, true));
        assert_eq!(pack.leader().unwrap().wolf.id(), 30);
        assert!(pack.leads(member(30, true).wolf));
        assert!(!pack.leads(member(2, true).wolf));
        let absent = pack.members[0].take();
        assert_eq!(pack.leader().unwrap().wolf.id(), 2);
        assert!(pack.leads(member(2, true).wolf));
        pack.members[0] = absent;
        assert_eq!(pack.leader().unwrap().wolf.id(), 30);
        pack.members[0] = None;
        pack.members[2] = None;
        assert!(pack.leader().is_none());
    }

    #[test]
    fn hysteresis_and_a_bounded_delay_after_long_lived_pressure() {
        let mut social = Social::default();
        social.update(0, 6.);
        assert!(!social.regrouping(0));
        social.update(5, 6.5);
        social.update(10, 5.);
        assert!(social.regrouping(10));
        social.fleeing(250);
        social.update(255, 18.);
        assert!(social.regrouping(369));
        assert!(!social.regrouping(370));
        // A blocked follower keeps trying even when a new hunt is allowed.
        assert!(social.apart_since.is_some());
        social.update(375, 4.5);
        social.update(380, 6.);
        assert!(social.apart_since.is_none());
    }

    #[test]
    fn approach_with_space_and_bounded_anticipation() {
        let p = [0.; 3];
        let head = [11., 0., 0.];
        assert_eq!(trail(p, head, p), [8.5, 0., 0.]);
        assert_eq!(trail(p, head, [0., 1., 2.]), [8.5, 0., 1.5]);
        assert_eq!(waypoint(p, trail(p, [0., 0., 60.], p), None), [0., 0., 12.]);
    }

    #[test]
    fn reunion_skirts_a_visible_player_on_either_side() {
        let pos = [-10., 0., 0.];
        let goal = [10., 0., 0.];
        for z in [-2., 2.] {
            let player = [0., 0., z];
            let via = skirt(pos, goal, player, false);
            assert!(via[2] * z < 0.);
            assert!(distance(via, player) > 7.);
        }
        assert_eq!(skirt(pos, goal, [0., 0., 9.], false), goal);
        assert_eq!(skirt(pos, goal, [-12., 0., 0.], false), goal);
    }

    #[test]
    fn a_wounded_follower_keeps_the_flight_radius_on_the_way_home() {
        let pos = [-18., 0., 10.];
        let goal = [18., 0., 10.];
        let player = [0.; 3];
        assert_eq!(skirt(pos, goal, player, false), goal);
        let via = skirt(pos, goal, player, true);
        assert_ne!(via, goal);
        assert!(distance(via, player) > mind::SAFE_GAP);
        let near = skirt([-21., 0., 0.], [-5., 0., 0.], player, true);
        assert!(near[0] <= -mind::SAFE_GAP);
        let start = [-16., 0., 0.];
        let destination = trail(start, [19., 0., 0.], [0.; 3]);
        let first = waypoint(start, destination, Some((player, true)));
        assert!(first[2].abs() > 1. && distance(first, player) > mind::SAFE_GAP);
    }
}

#[cfg(test)]
mod module_tests {
    use super::super::Motive;
    use super::*;
    use crate::test_world::TestWorld;
    use mod_api::testing::FakeHost;

    fn listen(h: &mut FakeHost, distance: f64, leader: bool, now: i64) -> Member {
        let mut mate = Member {
            wolf: EntityRef::new(WorldEpoch::new(1), 1),
            pos: [distance, 0., 0.],
            adult: true,
            flight: None,
            news: None,
        };
        mate.listen(h, [0.; 3], now, leader);
        mate
    }

    #[test]
    fn distant_members_keep_formation_but_only_the_leader_can_signal_flight() {
        let mut h = FakeHost::new();
        let wolf = EntityRef::new(WorldEpoch::new(1), 1);
        let mut brain = Brain {
            state: State::Retreat(RetreatReason::Fire),
            last_tick: Some(10),
            hit: Some((7, 18)),
            ..Brain::default()
        };
        brain.psyche.fear = 1.;
        runtime::seed_memory(&mut h, wolf, brain);
        let near = listen(&mut h, 14., false, 15);
        assert_eq!(near.news.unwrap().hit, Some((7, 18)));
        assert_eq!(near.flight, Some(RetreatReason::Fire));
        let far = listen(&mut h, 14.01, false, 15);
        assert!(far.news.is_none() && far.flight.is_none());
        let head = listen(&mut h, 14.01, true, 15);
        assert!(head.news.is_none());
        assert_eq!(head.flight, Some(RetreatReason::Fire));
        assert!(listen(&mut h, 14.01, true, 16).flight.is_none());
    }

    #[test]
    fn a_later_observer_reads_the_latest_report_without_renewing_it() {
        let mut h = FakeHost::new();
        let new_wolf = listen(&mut h, 9., false, 7);
        assert!(!new_wolf.news.unwrap().impaired);
        runtime::seed_memory(&mut h, new_wolf.wolf, Brain::default());
        let first = listen(&mut h, 9., false, 7).news.unwrap();
        assert!(first.hit.is_none());
        runtime::record_hit(&mut h, new_wolf.wolf, 42, 7);
        let until = 7 + mind::HURT_TICKS;
        assert_eq!(
            listen(&mut h, 9., false, 7).news.unwrap().hit,
            Some((42, until))
        );
        runtime::frighten(&mut h, new_wolf.wolf, 80);
        assert!(listen(&mut h, 9., false, 7).news.unwrap().impaired);
        assert!(listen(&mut h, 9., false, until).news.unwrap().hit.is_none());
    }

    #[test]
    fn a_hunt_interrupted_by_fire_turns_into_a_pack_retreat_then_reunion() {
        let mut w = TestWorld::new(5);
        let mut leader = Brain::default();
        leader.reset_target(Some(10));
        leader.body.injury(0, 1., false);
        let mut s = Surroundings {
            visible: true,
            night: true,
            d: 8.,
            ..Default::default()
        };
        for tick in 0..=14 {
            s.now = w.now;
            leader.observe(&s, [0.; 3], [8., 0., 0.]);
            leader.step(&s, false, || Some(0x10000));
            if tick == 0 {
                assert!(matches!(leader.state, State::Watch { .. }));
            }
            if tick == 2 {
                assert_eq!(leader.state, State::Shadow);
            }
            w.advance(5);
        }
        assert_eq!(leader.state, State::Attack(Motive::Hunt));
        s.now = w.now;
        leader.step(&s, true, || unreachable!());
        let mut pack = Pack::default();
        pack.members[0] = Some(Member {
            wolf: EntityRef::new(WorldEpoch::new(1), 1),
            adult: true,
            pos: [0.; 3],
            flight: leader.reported_flight(w.now),
            news: Some(News::from_brain(&leader, w.now)),
        });
        let me = EntityRef::new(WorldEpoch::new(1), 2);
        let mut follower = Brain::default();
        let mut social = Social::default();
        social.update(w.now, 12.);
        social.react(&pack, me, [12., 0., 0.], w.now, &follower, || {
            w.roll() as u16
        });
        assert!(social.following());
        s.wolves.follow = social.following();
        follower.step(&s, false, || unreachable!());
        assert_eq!(follower.state, State::Retreat(RetreatReason::Follow));
        w.advance(5);
        pack.members[0].as_mut().unwrap().flight = None;
        social.react(&pack, me, [4., 0., 0.], w.now, &follower, || unreachable!());
        social.update(w.now, 4.);
        assert!(!social.following() && !social.regrouping(w.now));
    }
}
