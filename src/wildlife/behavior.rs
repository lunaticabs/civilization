//! Decisions are staggered, pathfinding and collision remain the mob's own.
//! The selector locks keep the template's taming, pack retaliation and hunting
//! goals from overriding a retreat or giving herbivores a wolf attack.
use super::*;
mod calls;

type Point = [f64; 3];
pub struct Wild(pub Species);
pub struct Wary;
struct Control(GoalFlags);
impl Goal for Control {
    fn flags(&self) -> GoalFlags {
        self.0
    }
    fn can_use(&mut self, _: &mut GoalContext) -> bool {
        true
    }
}
#[mod_api::horizon_part]
impl EntityPart for Wild {
    fn register_goals(&self, g: &mut GoalRegistrar) {
        g.add_goal(0, Control(GoalFlags::MOVE.union(GoalFlags::LOOK)));
        g.add_target_goal(0, Control(GoalFlags::TARGET));
    }
    fn general_entity_tick(&self, h: &mut dyn ServerHost, e: &mut GeneralEntityTickEvent) {
        let _ = think(h, e.entity, self.0);
    }
}
#[mod_api::horizon_part]
impl EntityPart for Wary {
    fn register_goals(&self, g: &mut GoalRegistrar) {
        g.add_goal(
            1,
            Flight {
                escape: None,
                ticks: 0,
            },
        );
    }
}
struct Flight {
    escape: Option<Point>,
    ticks: u8,
}
impl Goal for Flight {
    fn flags(&self) -> GoalFlags {
        GoalFlags::MOVE
    }
    fn can_use(&mut self, c: &mut GoalContext) -> bool {
        let h = c.host();
        let a = c.mob().entity();
        self.escape = a.level(h).and_then(|l| {
            let pos = a.position(h)?;
            let (p, target, d) = nearest(h, l, pos)?;
            if d > if p.entity().is_shift_key_down(h) == Some(true) {
                3.
            } else {
                8.
            } {
                return None;
            }
            Some(offset(pos, target, 8.))
        });
        self.escape.is_some()
    }
    fn start(&mut self, c: &mut GoalContext) {
        self.ticks = 12;
        if let Some(at) = self.escape {
            c.move_to(at, 1.55);
        }
    }
    fn can_continue(&mut self, _: &mut GoalContext) -> bool {
        self.ticks > 0
    }
    fn tick(&mut self, _: &mut GoalContext) {
        self.ticks = self.ticks.saturating_sub(1);
    }
}
fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2]).hypot(a[1] - b[1])
}
fn offset(mut pos: Point, from: Point, n: f64) -> Point {
    let dx = pos[0] - from[0];
    let dz = pos[2] - from[2];
    let d = dx.hypot(dz);
    if d < 0.01 {
        pos[0] += n;
    } else {
        pos[0] += n * dx / d;
        pos[2] += n * dz / d;
    }
    pos
}
fn nearest(h: &dyn Host, l: LevelRef, pos: Point) -> Option<(PlayerRef, Point, f64)> {
    l.online_players(h)?
        .into_iter()
        .filter_map(|p| {
            if p.is_creative(h)? || p.is_spectator(h)? || !p.entity().is_alive(h)? {
                return None;
            }
            let at = p.entity().position(h)?;
            Some((p, at, distance(pos, at)))
        })
        .min_by(|a, b| a.2.total_cmp(&b.2))
}
fn radius(stage: &str, angry: bool) -> f64 {
    match stage {
        "roaring" => 14.,
        "coals" => 11.,
        "small" if !angry => 3.,
        _ => 0.,
    }
}
fn fire(h: &dyn Host, l: LevelRef, pos: Point, target: Point, angry: bool) -> Option<(Point, f64)> {
    let at = pos.map(|x| x.floor() as i32);
    l.block_entities(h, at.map(|x| x - 17), at.map(|x| x + 18))?
        .into_iter()
        .filter(|b| b.id == "civilization:hearth")
        .filter_map(|b| {
            let state = l.block_state(h, b.pos)?;
            let r = radius(state.property(&h.block_states(), "stage").ok()??, angry);
            if r == 0. {
                return None;
            }
            let center = b.pos.map(|x| x as f64 + 0.5);
            let d = distance(pos, center);
            if d < r + 1.5 || (d < r + 3. && distance(target, center) < r) {
                Some((center, r - d))
            } else {
                None
            }
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Flee,
    Wait,
    Stalk,
    Attack,
}
fn intent(
    a: Species,
    d: f64,
    night: bool,
    angry: bool,
    cover: bool,
    scent: bool,
    coat: bool,
) -> Action {
    use Action::*;
    if matches!(a, Deer | Sheep) {
        return if d < 11. || angry { Flee } else { Wait };
    }
    if angry {
        return Attack;
    }
    match a {
        Boar if d < 3.5 => Attack,
        Ox if d < 2.5 => Attack,
        Bear if d < 6. || (d < 10. && scent) => Attack,
        Croc if d < 5.5 => Attack,
        Wolf | Hyena if coat && d > 4. && !scent => Wait,
        Wolf if night && d < 21. => Attack,
        Hyena if (scent && d < 25.) || (night && d < 12.) => Attack,
        Cat if d < 4. || ((cover || night) && d < 9.) => Attack,
        Cat if (cover || night) && d < 17. => Stalk,
        Wolf | Hyena if d < 6. => Flee,
        _ => Wait,
    }
}
fn raw(id: &str) -> bool {
    crate::forage::MEATS.contains(&id)
}
fn forage(h: &mut dyn ServerHost, l: LevelRef, m: MobRef, pos: Point) -> bool {
    let Some(near) = l.entities_in(h, pos.map(|x| x - 18.), pos.map(|x| x + 18.)) else {
        return false;
    };
    let Some((item, food, at, d)) = near
        .into_iter()
        .filter_map(|a| {
            let item = h.item_entity(a)?;
            let food = item.stack(h)?;
            let at = a.position(h)?;
            raw(&food.item().id(h)).then_some((item, food, at, distance(pos, at)))
        })
        .min_by(|a, b| a.3.total_cmp(&b.3))
    else {
        return false;
    };
    if d < 1.6 {
        if let Some(rest) = food.shrink(1) {
            let _ = item.set_stack(h, rest);
        } else {
            item.entity().discard(h);
        }
        m.entity()
            .play_sound(h, "minecraft:entity.generic.eat", 0.7, 0.8);
    } else {
        m.move_to(h, at, 1.24);
    }
    true
}
fn think(h: &mut dyn ServerHost, a: EntityRef, species: Species) -> Option<()> {
    let l = a.level(h)?;
    let now = l.game_time(h)?;
    let t = now + i64::from(a.id());
    if t % 5 != 0 || !a.is_alive(h)? {
        return None;
    }
    let m = h.mob(a)?;
    if m.no_ai(h) == Some(true) || m.ai_paused(h) == Some(true) {
        return None;
    }
    if species == Croc && a.air_supply(h).is_some_and(|n| n < 250) {
        a.set_air_supply(h, 300);
    }
    let pos = a.position(h)?;
    let (p, at, d) = nearest(h, l, pos)?;
    if d > 40. {
        if m.is_aggressive(h) == Some(true) {
            m.set_aggressive(h, false);
            m.stop(h);
        }
        return None;
    }
    let night = (12000..23500).contains(&l.day_time(h)?.rem_euclid(24000));
    let wounded = m.living().last_attacker(h).is_some()
        && m.living().health(h)? < m.living().max_health(h)?;
    let angry = wounded
        || (m.is_aggressive(h) == Some(true) && matches!(species, Bear | Boar | Ox) && d < 13.);
    let person = LivingRef::new(p.entity());
    let predator = !matches!(species, Sheep | Deer);
    let peaceful = predator && l.difficulty(h) == Some("peaceful");
    // Let players hear nearby wildlife even through cover or from inside a fire circle.
    if predator && !peaceful {
        calls::warn(h, l, a, species, now, pos, d);
    }
    let mut flee = None;
    if predator && let Some((center, depth)) = fire(h, l, pos, at, angry) {
        m.set_aggressive(h, false);
        m.stop(h);
        if depth > -0.5 {
            flee = Some(center);
        } else {
            // Circle just outside the light instead of pathing through it.
            let [x, y, z] = offset(pos, center, 1.);
            let side = if a.id().is_multiple_of(2) { 1. } else { -1. };
            m.move_to(
                h,
                [
                    x + side * (z - center[2]) * 0.22,
                    y,
                    z - side * (x - center[0]) * 0.22,
                ],
                0.65,
            );
            m.look_at(h, at);
            return Some(());
        }
    }
    if predator
        && !angry
        && d < 5.5
        && [Hand::Main, Hand::Off].into_iter().any(|hand| {
            person
                .hand_item(h, hand)
                .is_some_and(|s| crate::paleo::flame(h, l, &s))
        })
    {
        flee = Some(at);
    }
    if let Some(away) = flee {
        m.stop(h);
        m.set_aggressive(h, false);
        let goal = offset(pos, away, 6.);
        a.set_velocity(
            h,
            [(goal[0] - pos[0]) * 0.045, 0.10, (goal[2] - pos[2]) * 0.045],
        );
        m.move_to(h, goal, 1.45);
        return Some(());
    }
    if species == Hyena && !angry && d > 3. && forage(h, l, m, pos) {
        m.set_aggressive(h, false);
        return Some(());
    }
    let scent = matches!(species, Hyena | Bear)
        && d < 26.
        && p.inventory(h)
            .is_some_and(|items| items.iter().any(|s| raw(&s.item().id(h))));
    let cell = a.block_position(h)?;
    let cover = species == Cat
        && (l.brightness(h, LightLayer::Sky, cell).unwrap_or(15) < 9
            || l.block_state(h, cell).is_some_and(|s| {
                crate::tools::FIBER_GRASS_BLOCKS.contains(&s.block().id(h).as_str())
            }));
    let coat = matches!(species, Wolf | Hyena)
        && person
            .equipment(h, EquipmentSlot::Chest)
            .is_some_and(|s| s.item().id(h) == "civilization:fur_coat");
    // A close pack comes to the aid of a wounded wolf, even in daylight.
    let pack = species == Wolf
        && !night
        && d < 15.
        && l.entities_in(h, pos.map(|x| x - 10.), pos.map(|x| x + 10.))
            .is_some_and(|near| {
                near.into_iter().any(|other| {
                    other != a
                        && other
                            .kind(h)
                            .is_some_and(|k| k.id(h) == "civilization:dire_wolf")
                        && LivingRef::new(other).last_attacker(h) == Some(p.entity())
                })
            });
    let action = if peaceful {
        Action::Wait
    } else {
        intent(species, d, night, angry || pack, cover, scent, coat)
    };
    m.set_aggressive(h, action == Action::Attack);
    match action {
        Action::Flee => {
            m.move_to(h, offset(pos, at, 10.), 1.56);
        }
        Action::Wait => {
            if species == Croc && a.is_in_water(h) == Some(true) {
                m.stop(h);
            } else if t % 80 == 0 && m.is_done(h) != Some(false) {
                let angle = (t as f64 * 1.72).sin() * std::f64::consts::PI;
                m.move_to(
                    h,
                    [pos[0] + 5. * angle.cos(), pos[1], pos[2] + 5. * angle.sin()],
                    0.72,
                );
            }
        }
        Action::Attack | Action::Stalk => {
            m.look_at(h, at);
            let visible = m.living().has_line_of_sight(h, p.entity()) == Some(true);
            let reach = if matches!(species, Ox | Bear | Croc) {
                2.3
            } else {
                1.8
            };
            if d < reach && visible && action == Action::Attack {
                if t % 20 == 0 {
                    let damage = match species {
                        Ox => 8.,
                        Boar => 6.,
                        Bear => 10.,
                        Cat => 9.,
                        Croc => 7.,
                        Wolf => 5.,
                        _ => 4.,
                    };
                    if p.entity()
                        .hurt(h, "minecraft:mob_attack", damage, Some(a), Some(a))
                        == Some(true)
                        && matches!(species, Boar | Ox)
                    {
                        let impulse = if species == Ox { 0.65 } else { 0.45 };
                        let k = impulse / d.max(0.1);
                        p.entity()
                            .push(h, [(at[0] - pos[0]) * k, 0.22, (at[2] - pos[2]) * k]);
                    }
                }
            } else {
                let pace = if action == Action::Stalk {
                    0.6
                } else if matches!(species, Boar | Ox) {
                    1.55
                } else {
                    1.23
                };
                if matches!(species, Cat | Croc | Boar | Wolf | Hyena)
                    && visible
                    && (2.0..5.).contains(&d)
                    && t % 30 == 0
                    && action == Action::Attack
                {
                    a.set_velocity(
                        h,
                        [
                            (at[0] - pos[0]) / d * 0.68,
                            0.25,
                            (at[2] - pos[2]) / d * 0.68,
                        ],
                    );
                }
                m.move_to(h, at, pace);
            }
        }
    }
    Some(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn threat_depends_on_species_and_conditions() {
        assert_eq!(
            intent(Wolf, 10., true, false, false, false, false),
            Action::Attack
        );
        assert_eq!(
            intent(Wolf, 10., false, false, false, false, false),
            Action::Wait
        );
        assert_eq!(
            intent(Wolf, 10., true, false, false, false, true),
            Action::Wait
        );
        assert_eq!(
            intent(Hyena, 17., false, false, false, true, false),
            Action::Attack
        );
        assert_eq!(
            intent(Cat, 7., false, false, false, false, false),
            Action::Wait
        );
        assert_eq!(
            intent(Cat, 7., false, false, true, false, false),
            Action::Attack
        );
        assert_eq!(
            intent(Boar, 10., false, true, false, false, false),
            Action::Attack
        );
        assert_eq!(
            intent(Deer, 10., false, true, false, false, false),
            Action::Flee
        );
        assert_eq!(
            intent(Bear, 5., false, false, false, false, false),
            Action::Attack
        );
    }
    #[test]
    fn only_open_fire_holds_angry_predators_at_range() {
        for stage in ["unlit", "ash", "hot_ash", "banked", "stack_1"] {
            assert_eq!(radius(stage, false), 0.);
        }
        assert_eq!(radius("small", true), 0.);
        for stage in ["roaring", "coals"] {
            assert!((10.0..=14.0).contains(&radius(stage, true)));
        }
    }
}
