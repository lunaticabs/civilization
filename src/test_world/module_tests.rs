use super::*;

#[test]
fn only_whittling_a_stick_proves_the_carving_skill() {
    let mut w = TestWorld::new(1);
    w.join(ALICE);
    let stick = "minecraft:stick";
    w.give(ALICE, 0, stick, 1);
    w.observe(ALICE);
    let item = w.slot(ALICE, 0).unwrap().clone();
    w.crafted(ALICE, "minecraft:stick", &item);
    assert_eq!(w.rank(ALICE, stick), 1);
    assert!(!w.mastered(ALICE, "skill.carve"));

    w.crafted(ALICE, "civilization:whittle_stick", &item);
    w.reload();
    assert_eq!(w.rank(ALICE, stick), 2);
    assert!(w.mastered(ALICE, "skill.carve"));
}

#[test]
fn reloading_reconstructs_both_players_and_resumes_the_random_stream() {
    let mut world = TestWorld::new(237);
    world.join(BOB);
    world.join(ALICE);
    world.give(BOB, 0, "civilization:firewood", 8);
    world.give(ALICE, -106, "minecraft:stick", 1);
    world.advance(71);
    let mut control = TestWorld::new(237);
    assert_eq!(world.roll(), control.roll());

    world.reload();

    assert_eq!(world.now, 71);
    assert_eq!(world.roll(), control.roll());
    assert_eq!(world.count(BOB, "civilization:firewood"), 8);
    assert_eq!(
        world.slot(ALICE, -106).unwrap().item(),
        world.key("minecraft:stick")
    );
    assert_eq!(world.count(ALICE, "civilization:firewood"), 0);
    assert_eq!(control.now, 0);
    assert!(control.player_data.is_empty());
}

#[test]
fn interrupted_strikes_banking_and_cooling_leave_one_ash_per_log() {
    let mut w = TestWorld::new(1);
    w.join(ALICE);
    w.hearth(CAMP, 2);
    for _ in 0..9 {
        assert!(!w.spark(ALICE, CAMP));
    }
    w.raining = true;
    assert!(!w.spark(ALICE, CAMP));
    w.reload();
    w.raining = false;
    assert!(w.spark(ALICE, CAMP));
    assert_eq!(w.stage(CAMP), "small");
    assert!(!w.bank(ALICE, CAMP));
    w.advance(600);
    assert_eq!(w.stage(CAMP), "roaring");
    assert!(w.bank(ALICE, CAMP));
    w.advance(1000);
    w.reload();
    assert_eq!(w.stage(CAMP), "banked");
    assert!(w.bank(ALICE, CAMP));
    w.advance(900);
    assert_eq!(w.stage(CAMP), "coals");
    w.advance(2600);
    assert_eq!(w.stage(CAMP), "hot_ash");
    assert_eq!(w.take_ash(ALICE, CAMP), None);
    w.advance(900);
    assert_eq!(w.take_ash(ALICE, CAMP), Some(2));
    assert!(!w.hearths.contains(&CAMP));
    assert_eq!(w.take_ash(ALICE, CAMP), None);
    assert_eq!(w.count(ALICE, "civilization:wood_ash"), 2);
    assert!(w.practiced(ALICE, "cool"));
}

#[test]
fn wet_night_the_cloak_stops_rain_but_not_immersion_and_drying_restores_comfort() {
    let mut w = TestWorld::new(123);
    w.join(ALICE);
    w.advance(18000);
    w.raining = true;
    let mut body = (0, false);
    for _ in 0..28 {
        w.advance(10);
        body = w.temperature(ALICE, CAMP, false, body.0);
    }
    assert!(body.1);
    w.give(ALICE, 102, "civilization:grass_cloak", 1);
    let sheltered = w.temperature(ALICE, CAMP, false, body.0);
    assert!(!sheltered.1 && sheltered.0 > body.0);
    for _ in 0..10 {
        w.advance(10);
        body = w.temperature(ALICE, CAMP, true, body.0);
    }
    assert!(body.1);
    w.raining = false;
    assert!(!w.temperature(ALICE, CAMP, false, body.0).1);
}

#[test]
fn opening_one_carcass_leaves_the_other_untouched_even_after_reload() {
    let mut w = TestWorld::new(10);
    w.join(ALICE);
    w.give(ALICE, -106, "civilization:flint_knife", 1);
    w.kill(ALICE, 12, "civilization:deer");
    w.kill(ALICE, 13, "minecraft:pig");
    let meat = w.loot(12, 0).unwrap();
    assert_eq!(meat.item(), w.key("minecraft:beef"));
    let pork = w.loot(13, 0).unwrap();
    assert_eq!(pork.item(), w.key("minecraft:porkchop"));
    assert!(w.butcher(ALICE, 12));
    assert!(w.take_loot(ALICE, 12, &meat, 0, true));
    w.reload();
    assert_eq!(w.loot(12, 0).unwrap().count(), 2);
    assert_eq!(w.loot(13, 0), Some(pork));
    assert!(w.butcher(ALICE, 13));
    assert_eq!(w.slot(ALICE, -106).unwrap().damage(), 2);
}

#[test]
fn live_wildlife_blocks_default_interaction_while_carcasses_open_and_other_entities_pass_through() {
    let mut w = TestWorld::new(1);
    for (kind, expected) in [
        ("civilization:deer", Some(InteractionResult::Fail)),
        (
            "civilization:carcass_deer",
            Some(InteractionResult::Success),
        ),
        ("minecraft:villager", None),
    ] {
        let mut event = EntityInteractEvent {
            dimension: "minecraft:overworld",
            hand: Hand::Main,
            entity: 42,
            kind,
            stack: None,
        };
        assert_eq!(
            crate::Mod.entity_interact(HostSide::Server(&mut w.host), &mut event),
            expected,
            "{kind}"
        );
    }
}

#[test]
fn blocked_vanilla_recipes_point_to_their_own_replacements_only() {
    let mut w = TestWorld::new(1);
    w.join(ALICE);
    for (name, hint) in [
        ("minecraft:torch", Some("action.civilization.craft_torch")),
        ("soul_torch", Some("action.civilization.craft_torch")),
        ("furnace", Some("action.civilization.craft_hearth")),
        (
            "minecraft:campfire",
            Some("action.civilization.craft_hearth"),
        ),
        (
            "minecraft:fishing_rod",
            Some("action.civilization.fish.vanilla"),
        ),
        (
            "minecraft:wooden_axe",
            Some("action.civilization.wooden_tools"),
        ),
        ("minecraft:stone_axe", None),
        ("other:torch", None),
    ] {
        let mut event = PrepareItemCraftEvent {
            player: ALICE,
            name,
            pos: None,
        };
        crate::Mod.prepare_item_craft(&mut w.host, &mut event);
        let sent = std::mem::take(&mut w.host.players.get_mut(ALICE).unwrap().action_bar);
        assert_eq!(sent, hint.map(crate::lang::tr).as_slice(), "{name}");
    }
}

#[test]
fn raw_meat_defaults_are_reduced_without_replacing_other_food_or_item_components() {
    struct Load;
    impl DataLoadContext for Load {
        fn origin(&self) -> DataLoadOrigin {
            DataLoadOrigin::ServerDataLoad
        }
        fn registry(&self, _: &str) -> Option<std::sync::Arc<[String]>> {
            None
        }
        fn fluid_key(&self, _: &str) -> Option<FluidKey> {
            None
        }
        fn setting(&self, _: &str, _: &str) -> Option<String> {
            None
        }
        fn mods(&self) -> LoadedMods {
            unreachable!()
        }
    }
    use mod_api::serde_json::json;
    for (item, expected) in [
        ("minecraft:beef", json!({"nutrition":1, "saturation":0.2})),
        (
            "minecraft:cooked_beef",
            json!({"nutrition":8, "saturation":12.8}),
        ),
    ] {
        let mut components = serde_json::Map::from_iter([
            (
                "minecraft:food".to_owned(),
                json!({"nutrition":8, "saturation":12.8}),
            ),
            ("minecraft:rarity".to_owned(), json!("common")),
        ]);
        crate::Mod.modify_default_components(
            &Load,
            &mut ModifyDefaultComponentsEvent {
                item,
                components: &mut components,
            },
        );
        assert_eq!(components["minecraft:food"], expected);
        assert_eq!(components["minecraft:rarity"], "common");
    }
}

#[test]
fn only_player_packed_baskets_suppress_normal_block_loot() {
    use crate::test_world::feature::Terrain;
    let world = register(|r| Terrain::new(r, &[crate::paleo::BASKET]));
    for (id, breaker, cancel) in [
        (crate::paleo::BASKET, Some(ALICE), true),
        (crate::paleo::BASKET, None, false),
        ("minecraft:dirt", Some(ALICE), false),
    ] {
        let mut event = BlockDropsEvent {
            dimension: LevelDimension::Overworld,
            pos: BlockPos::new(0, 69, 0),
            state: world.state(world.key(id)),
            breaker,
            breaker_entity: None,
            block_entity: None,
            tool: None,
            drops: &mut vec![],
            experience: 0,
            cancelled: false,
        };
        let outcome = crate::Mod.block_drops(&world, &mut event);
        assert_eq!(matches!(outcome, Flow::Cancel), cancel, "{id} {breaker:?}");
    }
}
