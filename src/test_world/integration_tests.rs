use super::*;

#[test]
fn coating_a_torch_earns_a_separate_technique_and_doubles_its_lifetime() {
    let mut w = TestWorld::new(1);
    w.join(ALICE);
    let torch = crate::paleo::lighting::TORCH;
    w.give(ALICE, 0, "civilization:firewood", 3);
    w.give(ALICE, 1, "civilization:fiber_cord", 1);
    w.fill(ALICE, "craft", torch).unwrap();
    let slot = w.craft_torch(ALICE).unwrap();
    assert!(w.practiced(ALICE, "craft/civilization:bundle_torch"));
    assert!(!w.practiced(ALICE, "coat"));

    let plain = w.host.players.get_mut(ALICE).unwrap().slots.remove(&slot);
    let resin = ItemStack::of(w.key("civilization:resin"));
    w.set_grid(ALICE, vec![plain, Some(resin), None, None]);
    let coated = w.craft_torch(ALICE).unwrap();
    w.reload();
    assert!(w.practiced(ALICE, "coat"));
    assert_eq!(w.count(ALICE, torch), 1);
    w.light_torch(ALICE, coated);
    let lit = |w: &TestWorld| {
        crate::paleo::flame_at(&w.host, w.slot(ALICE, coated).unwrap(), || Some(w.now))
    };
    w.advance(4799);
    assert!(lit(&w));
    w.advance(1);
    assert!(!lit(&w));
}

#[test]
fn only_the_collector_learns_the_recipe_at_a_shared_hearth_across_reload() {
    let mut w = TestWorld::new(237);
    w.join(ALICE);
    w.join(BOB);
    w.hearth(CAMP, 4);
    w.give(ALICE, 0, "civilization:roasting_spit", 1);
    w.give(ALICE, 1, "minecraft:porkchop", 1);
    w.observe(ALICE);
    assert!(w.cook(ALICE, CAMP, 4, 0, false));
    w.ignite(ALICE, CAMP);
    w.advance(1500);
    assert!(w.cook(ALICE, CAMP, 4, 1, false));
    w.advance(180);
    assert!(w.bank(ALICE, CAMP));
    w.advance(800);
    w.reload();
    assert!(!w.cook(BOB, CAMP, 4, 0, false));
    assert!(w.bank(ALICE, CAMP));
    w.advance(179);
    assert!(!w.cook(BOB, CAMP, 4, 0, false));
    w.advance(1);
    assert!(w.cook(BOB, CAMP, 4, 0, false));
    w.reload();
    assert_eq!(w.count(BOB, "minecraft:cooked_porkchop"), 1);
    assert_eq!(w.count(ALICE, "minecraft:porkchop"), 0);
    assert!(w.mastered(ALICE, "skill.fire"));
    assert!(!w.mastered(ALICE, "skill.cook"));
    assert!(w.practiced(BOB, "spit/minecraft:cooked_porkchop"));
    assert!(w.mastered(BOB, "skill.cook"));
    assert!(!w.mastered(BOB, "skill.fire"));
    assert!(!w.cook(ALICE, CAMP, 4, 1, false));
}

#[test]
fn glue_changes_both_saved_spear_durability_and_the_crafters_journal() {
    let mut w = TestWorld::new(1);
    let spear = "civilization:flint_spear";
    for (player, method) in [(ALICE, "craft"), (BOB, "bond")] {
        w.join(player);
        w.give(player, 0, "civilization:flint_spearhead", 1);
        w.give(player, 1, "minecraft:stick", 1);
        w.give(player, 2, "civilization:fiber_cord", 1);
        w.give(player, 3, "civilization:bone_glue", 1);
        w.fill(player, method, spear).unwrap();
        w.haft(player, spear).unwrap();
    }
    w.reload();
    for (player, durability, glued) in [(ALICE, 40, false), (BOB, 46, true)] {
        let item = w.slot(player, 0).unwrap();
        assert_eq!(item.item(), w.key(spear));
        assert_eq!(crate::paleo::haft::limit(item, 0), durability);
        assert_eq!(crate::paleo::haft::bonded(item), glued);
        assert_eq!(w.practiced(player, "bond/civilization:flint_spear"), glued);
        assert_eq!(w.count(player, "civilization:bone_glue"), u32::from(!glued));
    }
}

#[test]
fn knapped_blade_quality_reaches_the_hafted_knife_and_journal() {
    use crate::knapping::headless::Stone;
    let mut w = TestWorld::new(3);
    w.join(ALICE);
    let mut stone = Stone::new(CAMP, "minecraft:flint", "blade");
    for _ in 0..3 {
        w.advance(7);
        assert!(stone.strike(&w, true));
    }
    stone.collect(&mut w, ALICE, 0);
    w.give(ALICE, 1, "minecraft:stick", 1);
    w.give(ALICE, 2, "civilization:fiber_cord", 1);
    w.observe(ALICE);
    w.reload();
    let knife = "civilization:flint_knife";
    w.fill(ALICE, "craft", knife).unwrap();
    let slot = w.haft(ALICE, knife).unwrap();
    w.reload();
    assert_eq!(w.count(ALICE, "civilization:flint_blade"), 0);
    assert_eq!(w.count(ALICE, "civilization:fiber_cord"), 0);
    assert_eq!(w.count(ALICE, knife), 1);
    assert_eq!(
        crate::paleo::haft::limit(w.slot(ALICE, slot).unwrap(), 0),
        45
    );
    assert!(w.mastered(ALICE, "skill.stone"));
    assert!(w.mastered(ALICE, "skill.haft"));
    assert!(w.practiced(ALICE, "craft/civilization:flint_knife"));
}

#[test]
fn journal_fill_and_server_packing_conserve_split_wood_and_only_credit_the_crafter() {
    let mut w = TestWorld::new(4);
    w.join(ALICE);
    w.join(BOB);
    let bundle = "civilization:firewood_bundle";
    let wood = "civilization:firewood";
    w.give(ALICE, 0, "civilization:fiber_cord", 2);
    w.give(ALICE, 1, wood, 3);
    let before = w.host.players.get(ALICE).unwrap().slots.clone();
    assert_eq!(w.fill(ALICE, "pack", bundle), Err("fill.missing"));
    assert_eq!(w.host.players.get(ALICE).unwrap().slots, before);
    assert_eq!(w.rank(ALICE, bundle), 0);
    w.give(ALICE, 12, wood, 6);
    w.fill(ALICE, "pack", bundle).unwrap();
    assert_eq!(w.grid(ALICE).cells[1].as_ref().unwrap().count(), 8);
    assert!(w.pack_firewood(BOB).is_none());
    let slot = w.pack_firewood(ALICE).unwrap();
    assert!(w.pack_firewood(ALICE).is_none());
    w.reload();
    assert_eq!(w.count(ALICE, wood), 1);
    assert_eq!(w.count(ALICE, "civilization:fiber_cord"), 1);
    assert_eq!(w.count(ALICE, bundle), 1);
    assert_eq!(
        crate::hearth::bundling::groups(w.slot(ALICE, slot).unwrap()),
        1
    );
    assert_eq!(w.rank(ALICE, bundle), 2);
    assert_eq!(w.rank(BOB, bundle), 0);
}

#[test]
fn sleep_and_cold_relief_both_follow_the_current_hearth_stage() {
    let mut w = TestWorld::new(8);
    w.join(ALICE);
    w.advance(17000);
    w.hearth(CAMP, 1);
    w.ignite(ALICE, CAMP);
    let mat = [6, 69, -2];
    assert!(w.can_sleep(mat, 39, false));
    assert!(!w.can_sleep(mat, 40, false));
    w.advance(600);
    assert!(w.can_sleep(mat, 100, false));
    assert!(!w.can_sleep([7, 69, -2], 100, false));
    assert!(!w.can_sleep(mat, 100, true));
    w.raining = true;
    assert!(!w.can_sleep(mat, 100, false));
    assert_eq!(w.temperature(ALICE, mat, false, -80), (-72, false));
    assert!(w.bank(ALICE, CAMP));
    assert!(w.temperature(ALICE, mat, false, -80).1);
    w.raining = false;
    assert!(!w.can_sleep(mat, 40, false));
    assert!(w.bank(ALICE, CAMP));
    assert!(w.can_sleep(mat, 100, false));
    w.advance(1500);
    assert_eq!(w.stage(CAMP), "hot_ash");
    assert!(!w.can_sleep(mat, 100, false));
}

#[test]
fn two_players_with_the_same_loot_view_cannot_claim_the_same_meat() {
    let mut w = TestWorld::new(1);
    w.join(ALICE);
    w.join(BOB);
    w.kill(ALICE, 100, "civilization:deer");
    for player in [ALICE, BOB] {
        w.give(player, -106, "civilization:flint_knife", 1);
        assert!(w.butcher(player, 100));
    }
    let shown = w.loot(100, 0).unwrap();
    assert_eq!(shown.count(), 3);
    assert!(w.take_loot(ALICE, 100, &shown, 0, true));
    assert!(!w.take_loot(BOB, 100, &shown, 0, false));
    w.reload();
    let remaining = w.loot(100, 0).unwrap();
    assert_eq!(remaining.count(), 2);
    assert!(!w.take_loot(BOB, 100, &remaining, 0, false));
    assert!(w.butcher(BOB, 100));
    assert!(w.butcher(ALICE, 100));
    assert_eq!(w.slot(ALICE, -106).unwrap().damage(), 1);
    assert_eq!(w.slot(BOB, -106).unwrap().damage(), 0);
    assert!(w.take_loot(BOB, 100, &remaining, 0, false));
    assert!(!w.take_loot(ALICE, 100, &remaining, 0, false));
    assert!(w.loot(100, 0).is_none());
    assert_eq!(w.count(ALICE, "minecraft:beef"), 1);
    assert_eq!(w.count(BOB, "minecraft:beef"), 2);
    assert!(!w.practiced(BOB, "hunt"));
}

#[test]
fn a_spear_hunt_survives_reload_from_flight_through_butchery_and_cooking() {
    let mut w = TestWorld::new(9);
    w.join(BOB);
    w.give(BOB, 0, "civilization:flint_spear", 1);
    w.throw_spear(BOB, 0, 20, 75).unwrap();
    w.reload();
    let (hunter, damage) = w.spear_hit(75, false).unwrap();
    assert_eq!(hunter, BOB);
    assert_eq!(w.slot(BOB, 0).unwrap().damage(), 1);
    // Supply the server's death event for an already wounded deer.
    assert!(damage >= 7.);
    w.kill(hunter, 76, "civilization:deer");
    assert!(!w.butcher(hunter, 76));
    assert!(!w.practiced(hunter, "butcher"));
    w.give(hunter, -106, "civilization:flint_knife", 1);
    assert!(w.butcher(hunter, 76));
    let meat = w.loot(76, 0).unwrap();
    assert!(w.take_loot(hunter, 76, &meat, 0, false));
    assert_eq!(w.count(hunter, "minecraft:beef"), 3);
    w.hearth(CAMP, 4);
    w.give(hunter, 2, "civilization:griddle", 1);
    assert!(w.cook(hunter, CAMP, 8, 2, false));
    w.ignite(hunter, CAMP);
    w.advance(1500);
    assert!(w.cook(hunter, CAMP, 8, 1, false));
    w.advance(360);
    assert!(w.cook(hunter, CAMP, 8, 2, false));
    w.reload();
    assert_eq!(w.count(hunter, "minecraft:beef"), 2);
    assert_eq!(w.count(hunter, "minecraft:cooked_beef"), 1);
    assert!(w.practiced(hunter, "butcher"));
    assert_eq!(w.slot(hunter, -106).unwrap().damage(), 1);
    assert!(w.practiced(hunter, "throw"));
    assert!(w.practiced(hunter, "hunt"));
    assert!(w.practiced(hunter, "plate/minecraft:cooked_beef"));
}

#[test]
fn raw_and_burnt_pickups_give_items_without_inventing_cooking_credit() {
    let mut w = TestWorld::new(1);
    w.join(ALICE);
    w.hearth(CAMP, 4);
    w.ignite(ALICE, CAMP);
    w.advance(1500);
    let raw = "civilization:river_clam";
    w.give(ALICE, 0, raw, 2);
    assert!(w.cook(ALICE, CAMP, 0, 0, false));
    w.advance(239);
    assert!(w.cook(ALICE, CAMP, 0, 1, true));
    assert_eq!(w.count(ALICE, raw), 2);
    assert!(w.cook(ALICE, CAMP, 0, 0, false));
    w.advance(640);
    w.reload();
    assert!(w.cook(ALICE, CAMP, 0, 0, false));
    w.observe(ALICE);
    assert_eq!(w.count(ALICE, "civilization:burnt_food"), 1);
    assert_eq!(w.rank(ALICE, "civilization:burnt_food"), 1);
    assert!(!w.mastered(ALICE, "skill.cook"));
    assert!(!w.practiced(ALICE, "ash/civilization:roasted_clam"));
}

#[test]
fn a_partial_fit_leaves_inventory_loot_and_journal_unchanged_until_retry() {
    let mut w = TestWorld::new(7);
    w.join(ALICE);
    let meat = "minecraft:beef";
    w.kill(ALICE, 80, "civilization:deer");
    w.give(ALICE, -106, "civilization:flint_knife", 1);
    assert!(w.butcher(ALICE, 80));
    let shown = w.loot(80, 0).unwrap();
    let limit = w.host.max_stack_size(shown.item()).unwrap();
    w.give(ALICE, 0, meat, limit - 1);
    for slot in 1..36 {
        w.give(ALICE, slot, "minecraft:stick", 1);
    }
    let before = w.host.players.get(ALICE).unwrap().slots.clone();
    let progress = w.player_data[&ALICE].clone();
    assert!(!w.take_loot(ALICE, 80, &shown, 0, false));
    assert_eq!(w.host.players.get(ALICE).unwrap().slots, before);
    assert_eq!(w.loot(80, 0).as_ref(), Some(&shown));
    assert_eq!(w.player_data[&ALICE], progress);
    assert!(w.take_loot(ALICE, 80, &shown, 0, true));
    w.reload();
    assert_eq!(w.count(ALICE, meat), limit);
    assert_eq!(w.loot(80, 0).unwrap().count(), 2);
}

#[test]
fn reloading_a_shared_camp_preserves_the_harvest_and_every_players_progress() {
    fn run(interrupted: bool) -> TestWorld {
        // The first two seeded rolls give a double and a single harvest.
        let mut w = TestWorld::new(1);
        w.join(BOB);
        w.join(ALICE);
        w.hearth(CAMP, 4);
        w.ignite(ALICE, CAMP);
        w.advance(1500);
        w.kill(BOB, 90, "civilization:deer");
        w.give(BOB, -106, "civilization:flint_knife", 1);
        assert!(w.butcher(BOB, 90));
        let shown = w.loot(90, 0).unwrap();
        assert!(w.take_loot(BOB, 90, &shown, 0, true));
        w.give(ALICE, 0, "civilization:pine_cone", 2);
        for station in 0..2 {
            assert!(w.cook(ALICE, CAMP, station, 0, false));
            w.advance(137);
            if interrupted {
                w.reload();
            }
            w.advance(143);
            assert!(w.cook(BOB, CAMP, station, 1 + 2 * station as i32, false));
        }
        w
    }
    let mut continuous = run(false);
    let mut resumed = run(true);
    assert_eq!(resumed.count(BOB, "civilization:empty_pine_cone"), 2);
    assert_eq!(resumed.count(BOB, "civilization:pine_nuts"), 3);
    assert!(resumed.practiced(BOB, "ash/civilization:pine_nuts"));
    assert_eq!(resumed.loot(90, 0), continuous.loot(90, 0));
    assert_eq!(resumed.player_data, continuous.player_data);
    for player in [ALICE, BOB] {
        assert_eq!(
            resumed.host.players.get(player).unwrap().slots,
            continuous.host.players.get(player).unwrap().slots
        );
    }
    assert_eq!(
        resumed.host.level.block_entity_at(CAMP).unwrap().data,
        continuous.host.level.block_entity_at(CAMP).unwrap().data
    );
    assert_eq!(resumed.roll(), continuous.roll());
}
