use super::{tests::lit, *};

#[test]
fn only_a_loaded_hearth_takes_one_tinder_and_then_one_layer_of_bark() {
    for (id, material) in [
        (NEST, Tinder::Nest),
        (FLUFF, Tinder::Fluff),
        (PUNK, Tinder::Punk),
        (AMADOU, Tinder::Amadou),
    ] {
        let mut fire = Fire::default();
        assert_eq!(fire.prepare_unlit(id, 1, false), None);
        assert_eq!(fire.prepare_unlit(WOOD, 8, false), Some(Kindling::Wood(1)));
        assert_eq!(fire.prepare_unlit(BARK, 1, false), None);
        assert_eq!(fire.prepare_unlit(STICK, 1, false), None);
        assert_eq!(fire.prepare_unlit(id, 1, false), Some(Kindling::Tinder));
        assert_eq!(fire.prepare_unlit(FLUFF, 1, false), None);
        assert_eq!(fire.prepare_unlit(BARK, 1, false), Some(Kindling::Bark));
        fire = Fire::read(&fire.save());
        assert_eq!(fire.prepare_unlit(BARK, 1, false), None);
        assert_eq!(fire.tinder, material);
        assert_eq!(fire.wood, 1);
    }
}

#[test]
fn sneaking_adds_only_available_wood_up_to_eight() {
    let mut fire = Fire {
        wood: 4,
        ..Fire::default()
    };
    assert_eq!(fire.prepare_unlit(WOOD, 2, true), Some(Kindling::Wood(2)));
    assert_eq!(fire.wood, 6);
    assert_eq!(fire.prepare_unlit(WOOD, 8, true), Some(Kindling::Wood(2)));
    assert_eq!(fire.prepare_unlit(WOOD, 1, false), None);
    assert_eq!(fire.wood, 8);
    assert_eq!(fire.prepare_unlit(NEST, 1, false), Some(Kindling::Tinder));
    assert_eq!(fire.light_from_ember(NEST), Some(600));
}

#[test]
fn dampness_requires_adjacent_water_at_hearth_or_ground_height() {
    let origin = [-12, 72, 22];
    for x in -2_i32..=2 {
        for z in -2_i32..=2 {
            for y in -2..=1 {
                let at = [-12 + x, 72 + y, 22 + z];
                let (_, speed) = ignition_site(origin, "minecraft:plains", |p| p == at, || false);
                let adjacent = x.abs() + z.abs() == 1 && matches!(y, -1 | 0);
                assert_eq!(speed, if adjacent { 1 } else { 2 }, "water at {at:?}");
            }
        }
    }
}

#[test]
fn bark_compensates_for_dampness_without_slowing_sheltered_or_dry_ignition() {
    for (biome, covered, bark, strikes) in [
        ("minecraft:swamp", true, false, 20),
        ("minecraft:swamp", true, true, 10),
        ("minecraft:plains", false, true, 10),
        ("minecraft:plains", true, true, 5),
        ("minecraft:desert", false, true, 5),
    ] {
        let (_, speed) = ignition_site([0; 3], biome, |_| false, || covered);
        let mut fire = Fire {
            wood: 1,
            tinder: Tinder::Fluff,
            bark,
            ..Fire::default()
        };
        for n in 1..=strikes {
            assert_eq!(
                fire.strike(speed),
                n == strikes,
                "{biome}, covered={covered}, bark={bark}"
            );
        }
    }
}

#[test]
fn a_placed_bundle_only_takes_whole_stacks_and_returns_the_rope_once() {
    use PileAction::*;
    let mut pile = Fire {
        groups: 1,
        ..Fire::default()
    };
    for (id, count) in [(WOOD, 7), (WOOD, 9), (STICK, 8)] {
        assert_eq!(pile.use_pile(id, count, false), Some(Hint));
        assert_eq!(pile.groups, 1);
    }
    for n in 2..=4 {
        assert_eq!(pile.use_pile(WOOD, 8, false), Some(StoreStack));
        assert_eq!(pile.groups, n);
    }
    assert_eq!(pile.use_pile(WOOD, 8, true), Some(Hint));
    pile = Fire::read(&pile.save());
    for left in (0..4).rev() {
        assert_eq!(
            pile.use_pile("", 0, false),
            Some(TakeStack {
                return_cord: left == 0
            })
        );
        assert_eq!(pile.groups, left);
    }
    assert_eq!(pile.use_pile("", 0, false), None);
}

#[test]
fn sneaking_with_empty_hands_collects_the_remaining_bundle_intact() {
    let mut pile = Fire {
        groups: 3,
        ..Fire::default()
    };
    assert_eq!(pile.use_pile(WOOD, 8, true), Some(PileAction::StoreStack));
    assert_eq!(pile.use_pile("", 0, true), Some(PileAction::TakeBundle(4)));
    assert_eq!(pile.groups, 0);
    assert_eq!(pile.use_pile("", 0, true), None);
}

#[test]
fn a_cone_extends_coals_by_fifteen_seconds_but_fresh_wood_revives_flames() {
    for (id, seconds, stage) in [(cooking::CONE, 15, "coals"), (WOOD, 105, "roaring")] {
        let mut fire = lit(1);
        for _ in 1..75 * 20 {
            fire.tick(false);
        }
        assert_eq!(fire.stage(), "roaring");
        fire.tick(false);
        assert_eq!(fire.stage(), "coals");
        assert!(fire.top_up(id));
        assert_eq!(fire.stage(), stage);
        for _ in 1..(30 + seconds) * 20 {
            fire.tick(false);
        }
        assert_eq!(fire.stage(), "coals");
        fire.tick(false);
        assert_eq!(fire.stage(), "hot_ash");
        assert!(!fire.top_up(id));
    }
}

#[test]
fn refuelling_waits_for_enough_room_for_the_entire_item() {
    for (id, ticks) in [(cooking::CONE, 15 * 20), (WOOD, 105 * 20)] {
        let mut fire = lit(8);
        for _ in 1..ticks {
            fire.tick(false);
        }
        let snapshot = fire.save();
        assert!(!fire.top_up(id));
        assert_eq!(fire.save(), snapshot);
        fire.tick(false);
        assert!(!fire.top_up(STICK));
        assert!(fire.top_up(id));
        assert_eq!(fire.fuel, lit(8).fuel);
    }
}

#[test]
fn only_the_hearth_block_receives_the_initial_cold_fire_state() {
    struct Level;
    impl LevelHost for Level {}
    let keys = crate::test_world::register(resolve_keys);
    let create = |block, key| {
        let mut event = BlockEntityEvent {
            block,
            state: BlockStateRecord::new(key, 0).into(),
        };
        Hearth.block_entity(LevelSide::Server(&Level), &mut event)
    };
    let cold = Fire::read(&create(HEARTH, keys.block).unwrap());
    assert_eq!(cold.stage(), "unlit");
    assert_eq!(cold.fuel, 0);
    assert_eq!(create(loose::ID, keys.loose), None);
}

#[test]
fn the_hearth_ticks_and_syncs_tinder_and_bark_without_leaking_server_timers() {
    let host = mod_api::testing::FakeHost::new();
    let mut tick = BlockEntityTicksEvent {
        block: HEARTH,
        ticks: false,
    };
    Hearth.block_entity_ticks(&host, &mut tick);
    assert!(tick.ticks);

    let mut fire = Fire {
        wood: 4,
        tinder: Tinder::Fluff,
        bark: true,
        ..Fire::default()
    };
    assert!(!fire.strike(2));
    let mut entity = ModBlockEntity::default();
    entity.nbt = fire.save();
    let mut event = BlockEntityUpdateTagEvent {
        pos: [2, 70, 5],
        level: host.level.level(),
        entity: &entity,
    };
    let update = Hearth.block_entity_update_tag(&mut event).unwrap();
    let client = Fire::read(&update);
    assert_eq!(client.tinder, Tinder::Fluff);
    assert!(client.bark);
    assert_eq!(client.strike_progress, 0);
    assert_eq!(Fire::read(&entity.nbt), fire);
}

fn declared_blocks() -> Vec<Block> {
    let mut declared = vec![];
    blocks(&mut BlocksEvent {
        blocks: &mut declared,
    });
    declared
}

#[test]
fn the_hearth_and_wood_supplies_break_instead_of_sliding_or_being_replaced() {
    let all = declared_blocks();
    for id in [HEARTH, bow::BOARD, loose::ID] {
        let properties = &all.iter().find(|block| block.id == id).unwrap().properties;
        assert!(
            properties.hardness.is_some_and(|s| s > 0. && s < 1.),
            "{id}"
        );
        assert_eq!(properties.push_reaction, Some(PushReaction::Popped), "{id}");
        assert_eq!(properties.occludes, Some(false), "{id}");
        assert_eq!(properties.replaceable, Some(false), "{id}");
    }
}

#[test]
fn cooking_positions_are_selectable_without_adding_solid_obstacles() {
    let hearth = declared_blocks()
        .into_iter()
        .find(|b| b.id == HEARTH)
        .unwrap();
    let shapes = hearth.shapes.unwrap();
    let collision = hearth.collision_shapes.unwrap();
    let lights = hearth.state_light.unwrap();
    assert_eq!(hearth.default_state["stage"], "unlit");
    assert_eq!(hearth.default_state["rack"], "0");
    assert_eq!(collision.properties, ["stage"]);
    assert_eq!(shapes.properties, ["stage", "rack"]);
    for (stage, light, height) in [
        ("unlit", 0, 0.82),
        ("small", 3, 0.82),
        ("roaring", 15, 0.82),
        ("banked", 3, 0.3125),
        ("coals", 11, 0.33),
        ("hot_ash", 5, 0.3125),
        ("ash", 0, 0.125),
    ] {
        assert_eq!(lights.values[stage], light, "{stage}");
        let body = &collision.values[stage];
        assert_eq!(
            body.iter().map(|b| b[4]).fold(0., f64::max),
            height,
            "{stage}"
        );
        for rack in 0..32_u8 {
            let outline = &shapes.values[&format!("{stage},{rack}")];
            assert!(outline.starts_with(body));
            let tools = &outline[body.len()..];
            assert_eq!(tools.len(), rack.count_ones() as usize);
            for (slot, bit) in [(4, 1), (5, 2), (6, 4), (7, 8), (8, 16), (9, 16)] {
                let p = cooking::point(slot).map(f64::from);
                let selectable = tools
                    .iter()
                    .any(|b| (0..3).all(|i| (b[i]..=b[i + 3]).contains(&p[i])));
                assert_eq!(
                    selectable,
                    rack & bit != 0,
                    "{stage}, rack {rack}, slot {slot}"
                );
            }
        }
    }
}

#[test]
fn each_wood_bundle_is_centered_full_length_and_grows_with_the_number_of_stacks() {
    let hearth = declared_blocks()
        .into_iter()
        .find(|b| b.id == HEARTH)
        .unwrap();
    let outline = hearth.shapes.unwrap();
    let collision = hearth.collision_shapes.unwrap();
    let lights = hearth.state_light.unwrap();
    for (groups, width, height) in [(1, 8., 7.), (2, 12., 10.), (3, 14., 13.), (4, 16., 15.)] {
        let stage = format!("stack_{groups}");
        assert_eq!(lights.values[&stage], 0);
        let bands = &collision.values[&stage];
        assert_eq!(&outline.values[&format!("{stage},31")], bands);
        let mut widest = 0_f64;
        for &[x1, y1, z1, x2, y2, z2] in bands {
            assert_eq!((x1, x2), (0., 1.));
            assert!(0. <= y1 && y1 < y2 && y2 <= 1.);
            assert!(0. <= z1 && z1 < z2 && z2 <= 1.);
            assert_eq!(z1 + z2, 1.);
            widest = widest.max(z2 - z1);
        }
        assert_eq!(widest * 16., width);
        assert_eq!(bands.last().unwrap()[4] * 16., height);
    }
}

#[test]
fn breaking_the_prepared_hearth_returns_each_saved_material_once() {
    let (keys, tinder, wood, bark) = crate::test_world::register(|r| {
        (
            resolve_keys(r),
            [NEST, FLUFF, PUNK, AMADOU].map(|id| r.item_key(id)),
            r.item_key(WOOD),
            r.item_key(BARK),
        )
    });
    for (id, expected) in [NEST, FLUFF, PUNK, AMADOU].into_iter().zip(tinder) {
        let mut fire = Fire::default();
        fire.prepare_unlit(WOOD, 7, true).unwrap();
        fire.prepare_unlit(id, 1, false).unwrap();
        fire.prepare_unlit(BARK, 1, false).unwrap();
        let mut drops = vec![];
        Fire::read(&fire.save()).drops(&keys, &mut drops);
        assert_eq!(drops.len(), 3);
        assert!(drops.contains(&ItemStack::new(wood, 7).unwrap()));
        assert!(drops.contains(&ItemStack::of(expected)));
        assert!(drops.contains(&ItemStack::of(bark)));
    }
}

#[test]
fn breaking_a_placed_bundle_keeps_all_groups_bound_in_one_drop() {
    let keys = crate::test_world::register(resolve_keys);
    let mut pile = Fire {
        groups: 4,
        ..Fire::default()
    };
    pile.use_pile("", 0, false).unwrap();
    let mut drops = vec![];
    Fire::read(&pile.save()).drops(&keys, &mut drops);
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].item(), keys.bundle);
    assert_eq!(bundling::groups(&drops[0]), 3);
}

#[test]
fn smoke_rises_from_the_center_and_thins_as_the_fire_matures() {
    let keys = crate::test_world::register(resolve_keys);
    let pos = [-8, 63, 12];
    for (heat, expected) in [(0, 5), (599, 5), (600, 22), (1499, 22), (1500, 70)] {
        let (period, smoke) = smoke_at(&keys, heat, pos);
        assert_eq!(period, expected, "heat {heat}");
        assert_eq!(
            smoke.options.ty,
            if heat < 1500 {
                keys.smoke
            } else {
                keys.drill_smoke
            }
        );
        assert_eq!(smoke.pos[0], -7.5);
        assert_eq!(smoke.pos[2], 12.5);
        assert!((63.0..64.0).contains(&smoke.pos[1]));
        assert!(smoke.velocity[1] > 0.);
    }
}
