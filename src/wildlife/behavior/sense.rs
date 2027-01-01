use super::*;

pub(super) fn raw(id: &str) -> bool {
    crate::forage::MEATS.contains(&id)
}

pub(super) fn in_flame_range(distance: f64) -> bool {
    distance < 5.5
}

fn weapon(id: &str) -> bool {
    hunt::SPEARS.contains(&id)
        || id == hunt::HARPOON
        || crate::tools::KNIFE_IDS.contains(&id)
        || id.ends_with("_axe")
        || id.ends_with("_sword")
        || id.ends_with("_spear")
        || matches!(
            id,
            "minecraft:bow" | "minecraft:crossbow" | "minecraft:trident"
        )
}

pub(super) struct Focus<'a> {
    pub body: &'a Body,
    pub locked: bool,
    pub report: Option<u32>,
}

impl Focus<'_> {
    // A committed hunter only needs one target's gear and line of sight.
    // Keep the other positions for ally counts and reconsider on a new hit.
    fn keep_target(&self, kind: Species, now: i64, players: &[(PlayerRef, Point, f64)]) -> bool {
        let body = self.body;
        self.locked
            && !body.afraid(now)
            && !(kind == Wolf && body.hurt_until - mind::HURT_TICKS == now)
            && players
                .iter()
                .any(|(p, _, d)| Some(p.entity().id()) == body.target && *d <= 40.)
    }

    fn priority(&self, kind: Species, s: &Surroundings, current: bool) -> f64 {
        let body = self.body;
        // When frightened, get away from the closest player even if a more
        // vulnerable one was the original target.
        if body.afraid(s.now) {
            return s.d + if kind == Wolf && !s.visible { 40. } else { 0. };
        }
        if kind == Wolf && s.attacker && s.visible && body.hurt_until - mind::HURT_TICKS == s.now {
            return -250.;
        }
        if current && self.locked {
            return -200.;
        }
        if s.attacker {
            return -100.;
        }
        let mut cost = s.d + if s.visible { 0. } else { 40. };
        if matches!(kind, Wolf | Hyena | Cat) {
            cost += 5. * s.allies.min(2) as f64;
            if s.weak {
                cost -= 6.;
            }
            if s.armed {
                cost += 3.;
            }
            if kind == Hyena {
                cost -= 2. * s.meat.min(5) as f64;
            }
        }
        if current {
            cost -= 3.;
        }
        cost
    }
}

pub(super) struct Target {
    pub player: PlayerRef,
    pub at: Point,
    pub scene: Surroundings,
    pub flame: bool,
}

// A panicking leader has already chosen flight. Use the engine's full
// eye-to-eye sight test instead of the acquisition range for new hunts.
// Hidden players, including the previous target, cannot sustain flight.
pub(super) fn visible_threat(
    h: &dyn Host,
    l: LevelRef,
    a: EntityRef,
    pos: Point,
    now: i64,
) -> Option<Target> {
    let wolf = LivingRef::new(a);
    let (player, at, d) = players(h, l, pos)
        .filter(|(p, _, _)| wolf.has_line_of_sight(h, p.entity()) == Some(true))
        .min_by(|a, b| a.2.total_cmp(&b.2))?;
    let person = LivingRef::new(player.entity());
    let flame = in_flame_range(d)
        && [Hand::Main, Hand::Off].into_iter().any(|hand| {
            person
                .hand_item(h, hand)
                .is_some_and(|stack| crate::paleo::flame(h, l, &stack))
        });
    Some(Target {
        player,
        at,
        scene: Surroundings {
            now,
            d,
            visible: true,
            ..Default::default()
        },
        flame,
    })
}

fn facing_animal(pos: Point, at: Point, d: f64, view: Point) -> bool {
    (pos[0] - at[0]) * view[0] + (pos[2] - at[2]) * view[2] > 0.45 * d
}

pub(super) fn select(
    h: &dyn Host,
    l: LevelRef,
    a: EntityRef,
    kind: Species,
    pos: Point,
    focus: Focus<'_>,
    now: i64,
) -> Option<Target> {
    let body = focus.body;
    let players = players(h, l, pos)
        .filter(|(_, _, d)| *d <= 50.)
        .collect::<Vec<_>>();
    let attacker = (now < body.hurt_until)
        .then(|| LivingRef::new(a).last_attacker(h))
        .flatten();
    let stay = focus.keep_target(kind, now, &players);
    let mut best = None;
    let mut lowest = f64::INFINITY;
    for &(p, at, d) in &players {
        let current = body.target == Some(p.entity().id());
        if d > 40. || (stay && !current) {
            continue;
        }
        let entity = p.entity();
        let person = LivingRef::new(entity);
        let visible = LivingRef::new(a).has_line_of_sight(h, entity) == Some(true);
        let mut s = Surroundings {
            now,
            d,
            visible,
            attacker: attacker == Some(entity),
            ..Default::default()
        };
        let mut flame = false;
        if visible || kind != Wolf {
            s.allies = players
                .iter()
                .filter(|(other, point, _)| other.entity() != entity && distance(*point, at) < 10.)
                .count();
        }
        if !matches!(kind, Deer | Sheep) && (visible || kind != Wolf) {
            for hand in [Hand::Main, Hand::Off] {
                if let Some(stack) = person.hand_item(h, hand) {
                    s.armed |= weapon(&stack.item().id(h));
                    flame |= in_flame_range(d) && crate::paleo::flame(h, l, &stack);
                }
            }
            s.watched = visible
                && entity
                    .view_vector(h)
                    .is_some_and(|v| facing_animal(pos, at, d, v));
            if matches!(kind, Wolf | Hyena | Cat) {
                s.weak = person
                    .health(h)
                    .zip(person.max_health(h))
                    .is_some_and(|(hp, max)| hp < max * 0.60)
                    || p.food(h).is_some_and(|f| f.level <= 6);
                s.coat = person
                    .equipment(h, EquipmentSlot::Chest)
                    .is_some_and(|s| s.item().id(h) == "civilization:fur_coat");
            }
            if matches!(kind, Hyena | Bear) && d < 26. {
                s.meat = p
                    .inventory(h)
                    .unwrap_or_default()
                    .iter()
                    .filter(|s| raw(&s.item().id(h)))
                    .map(ItemStack::count)
                    .sum();
            }
        }
        let mut cost = focus.priority(kind, &s, current);
        if focus.report == Some(entity.id()) && !body.afraid(now) {
            cost -= 6.;
        }
        if cost < lowest {
            best = Some(Target {
                player: p,
                at,
                scene: s,
                flame,
            });
            lowest = cost;
        }
    }
    best
}

#[derive(Default)]
pub(super) struct Nearby {
    pub food: Option<(EntityRef, Point)>,
    pub rank: usize,
    pub herd: Option<Point>,
}

pub(super) fn nearby(
    h: &mut dyn ServerHost,
    l: LevelRef,
    a: EntityRef,
    pos: Point,
    kind: Species,
    target: &mut Target,
) -> Nearby {
    let mut near = Nearby::default();
    let s = &mut target.scene;
    if !matches!(kind, Hyena | Bear | Ox | Boar) || s.peaceful {
        return near;
    }
    let radius = if kind == Hyena { 18. } else { 12. };
    let Some(others) = l.entities_in(h, pos.map(|v| v - radius), pos.map(|v| v + radius)) else {
        return near;
    };
    for other in others {
        if other == a || other.is_alive(h) != Some(true) {
            continue;
        }
        let Some(at) = other.position(h) else {
            continue;
        };
        let d = distance(pos, at);
        if d > radius {
            continue;
        }
        let Some(id) = other.kind(h).map(|k| k.id(h)) else {
            continue;
        };
        if animal(&id) == Some(kind) && d <= 12. {
            let living = LivingRef::new(other);
            let baby = living.baby(h) == Some(true);
            if baby && matches!(kind, Bear | Ox | Boar) && distance(at, target.at) < 6. {
                s.guarding = true;
            }
            if living.last_attacker(h) == Some(target.player.entity())
                && (other.hurt_time(h).unwrap_or(0) > 0 || s.now < memory(h, other).body.hurt_until)
            {
                s.aid = true;
            }
            if !baby
                && living
                    .health(h)
                    .zip(living.max_health(h))
                    .is_some_and(|(hp, max)| hp > mind::CRITICAL_HP * max)
            {
                s.pack += 1;
                near.rank += usize::from(other.id() < a.id());
                if near.herd.is_none_or(|old| distance(old, pos) > d) {
                    near.herd = Some(at);
                }
            }
        } else if matches!(kind, Hyena | Bear) {
            let meat = if id.starts_with("civilization:carcass_") {
                hunt::carcass::has_meat(h, other)
            } else {
                id == "minecraft:item"
                    && h.item_entity(other)
                        .and_then(|i| i.stack(h))
                        .is_some_and(|s| raw(&s.item().id(h)))
            };
            if !meat {
                continue;
            }
            if kind == Bear && d < 6. && distance(at, target.at) < 6. {
                s.guarding = true;
            }
            if kind == Hyena
                && near.food.is_none_or(|(_, old)| distance(old, pos) > d)
                && LivingRef::new(a).has_line_of_sight(h, other) == Some(true)
            {
                near.food = Some((other, at));
                s.food = true;
            }
        }
    }
    near
}

pub(super) fn cover(h: &dyn Host, l: LevelRef, point: Point) -> bool {
    let cell = point.map(|x| x.floor() as i32);
    l.brightness(h, LightLayer::Sky, cell).unwrap_or(15) < 9
        || l.block_state(h, cell)
            .is_some_and(|s| crate::tools::FIBER_GRASS_BLOCKS.contains(&s.block().id(h).as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reconsider_a_locked_target_when_alarm_or_a_new_wolf_injury_interrupts_the_hunt() {
        use mod_api::prelude::PlayersHost;
        let mut h = mod_api::testing::FakeHost::new();
        h.join(1, 11);
        h.join(2, 12);
        let target = h.player(1).unwrap();
        let other = h.player(2).unwrap();
        let mut body = Body::default();
        body.target = Some(target.entity().id());
        body.hurt_until = 160;
        let keep = |body: &Body, kind, now, locked, distance| {
            Focus {
                body,
                locked,
                report: None,
            }
            .keep_target(
                kind,
                now,
                &[
                    (other, [1., 0., 0.], 1.),
                    (target, [0., 0., distance], distance),
                ],
            )
        };
        assert!(!keep(&body, Wolf, 100, true, 40.));
        assert!(keep(&body, Hyena, 100, true, 40.));
        assert!(keep(&body, Wolf, 101, true, 40.));
        assert!(!keep(&body, Wolf, 101, true, 40.01));
        assert!(!keep(&body, Wolf, 101, false, 10.));
        body.frighten(120);
        assert!(!keep(&body, Wolf, 119, true, 10.));
        assert!(keep(&body, Wolf, 120, true, 10.));
    }

    #[test]
    fn only_a_view_toward_the_animal_counts_as_watching_it() {
        let player = [-20., 64., 8.];
        let facing = |animal, view| facing_animal(animal, player, 10., view);
        let east = [-10., 64., 8.];
        assert!(!facing(east, [-1., 0., 0.]));
        assert!(!facing(east, [0.45, 0., (1. - 0.45_f64.powi(2)).sqrt()]));
        assert!(facing(east, [0.6, 0., 0.8]));
        assert!(facing([-20., 64., -2.], [0., 0., -1.]));
        assert!(!facing([-20., 64., -2.], [0.96, 0., -0.28]));
        assert!(!facing([-14., 64., 16.], [0.8, 0., -0.6]));
    }

    #[test]
    fn prefer_an_isolated_weakened_player_but_keep_a_nearby_target() {
        let focus = Focus {
            body: &Body::default(),
            locked: false,
            report: None,
        };
        let score = |kind, s: &Surroundings, current| focus.priority(kind, s, current);
        let mut s = Surroundings {
            d: 10.,
            visible: true,
            ..Default::default()
        };
        let plain = score(Wolf, &s, false);
        assert!(score(Wolf, &s, true) < plain);
        s.d += 4.;
        s.weak = true;
        assert!(score(Wolf, &s, false) < plain);
        s.allies = 1;
        s.armed = true;
        assert!(score(Wolf, &s, false) > plain);
        assert_eq!(score(Bear, &s, false), 14.);
        let hungry = score(Hyena, &s, false);
        s.meat = 5;
        assert!(score(Hyena, &s, false) < hungry);
        assert!(weapon(hunt::SPEARS[0]) && weapon("civilization:flint_crude_axe"));
        assert!(!weapon("minecraft:stick"));
    }

    #[test]
    fn retreat_from_the_nearest_threat_instead_of_chasing_weaker_prey() {
        let near = Surroundings {
            d: 3.,
            armed: true,
            visible: true,
            ..Default::default()
        };
        let far = Surroundings {
            d: 9.,
            attacker: true,
            weak: true,
            visible: true,
            ..Default::default()
        };
        let mut body = Body::default();
        let closer = |body: &Body| {
            let focus = Focus {
                body,
                locked: true,
                report: None,
            };
            focus.priority(Wolf, &near, false) < focus.priority(Wolf, &far, true)
        };
        assert!(!closer(&body));
        body.frighten(180);
        assert!(closer(&body));
    }
}
