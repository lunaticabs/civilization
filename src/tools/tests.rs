use super::*;
use crate::test_world::{ALICE, feature::Terrain, register};

#[test]
fn tools_slow_the_attack_cooldown_without_removing_the_ability_to_attack() {
    let mut list = vec![];
    declare_items(&mut ItemsEvent { items: &mut list });
    for spec in TOOL_SPECS {
        let declared = list.iter().find(|item| item.id == spec.id).unwrap();
        let (_, Some(Tag::List(attrs))) = declared
            .components
            .iter()
            .find(|(k, _)| k == "minecraft:attribute_modifiers")
            .unwrap()
        else {
            panic!("{}", spec.id)
        };
        let speed = attrs
            .iter()
            .find_map(|tag| {
                let Tag::Compound(values) = tag else {
                    return None;
                };
                if values.get(&"type".into())? != &Tag::String("minecraft:attack_speed".into()) {
                    return None;
                }
                let Tag::Double(amount) = values.get(&"amount".into())? else {
                    return None;
                };
                Some(4.0 + f64::from_bits(*amount))
            })
            .expect("weapon attack speed");
        assert!(speed > 0. && speed < 4., "{} {speed}", spec.id);
    }
}

#[test]
fn digging_sticks_target_roots_and_knives_cut_webs_faster_than_leaves() {
    let speed = |item: &str, block: &str| {
        let spec = TOOL_SPECS.iter().find(|s| s.id == item).unwrap();
        let Tag::Compound(tool) = build_tool_component(spec)? else {
            return None;
        };
        let Tag::List(rules) = tool.get(&"rules".into())? else {
            return None;
        };
        rules.iter().find_map(|rule| {
            let Tag::Compound(r) = rule else { return None };
            if r.get(&"blocks".into())? != &Tag::String(block.into()) {
                return None;
            }
            let Tag::Float(bits) = r.get(&"speed".into())? else {
                return None;
            };
            Some(f32::from_bits(*bits))
        })
    };
    for block in [
        "civilization:river_clam_bed",
        "civilization:wild_yam_plant",
        "civilization:cattail_stem",
    ] {
        assert_eq!(speed(crate::forage::STICK, block), Some(5.));
        assert_eq!(speed(crate::forage::HARD, block), Some(6.));
        assert_eq!(speed("civilization:flint_knife", block), None);
    }
    assert_eq!(
        speed("civilization:flint_knife", "#minecraft:leaves"),
        Some(3.)
    );
    assert_eq!(
        speed("civilization:flint_knife", "minecraft:cobweb"),
        Some(6.)
    );
}

#[test]
fn logs_and_saplings_pay_only_the_appropriate_breaker_once() {
    let (keys, mut t, axe, log) = register(|r| {
        (
            resolve_keys(r),
            Terrain::new(r, &["minecraft:oak_log", YOUNG, SMALL]),
            r.item_key("minecraft:iron_axe"),
            r.item_key("minecraft:oak_log"),
        )
    });
    let pos = [-3, 69, 2];
    let axe = ItemStack::of(axe);
    let knife = ItemStack::of(keys.knives[0]);
    for (id, breaker, tool, expected, xp) in [
        ("minecraft:oak_log", Some(ALICE), None, None, 0),
        ("minecraft:oak_log", Some(ALICE), Some(&knife), None, 0),
        (
            "minecraft:oak_log",
            Some(ALICE),
            Some(&axe),
            Some((log, 1)),
            4,
        ),
        ("minecraft:oak_log", None, None, Some((log, 1)), 4),
        (YOUNG, Some(ALICE), None, Some((keys.wood, 1)), 0),
        (YOUNG, None, None, None, 0),
        (SMALL, Some(ALICE), Some(&knife), None, 0),
        (SMALL, Some(ALICE), Some(&axe), Some((keys.wood, 2)), 0),
        (SMALL, None, Some(&axe), None, 0),
    ] {
        t.set(pos, id);
        let mut drops = vec![ItemDrop::new(ItemStack::of(log), [0.; 3], [0.; 3], 10)];
        let mut event = t.break_at(pos, breaker, tool, &mut drops);
        event.experience = 4;
        harvest(&t, &mut event, Some(&keys));
        assert_eq!(event.experience, xp);
        assert_eq!(drops.len(), usize::from(expected.is_some()), "{id}");
        if let Some((key, n)) = expected {
            assert_eq!(drops[0].stack, ItemStack::new(key, n).unwrap());
        }
    }
}

#[test]
fn pruning_preserves_saplings_and_replaces_the_vanilla_stick_roll_only_once() {
    let (keys, mut t, sapling) = register(|r| {
        (
            resolve_keys(r),
            Terrain::new(r, &["minecraft:oak_leaves"]),
            r.item_key("minecraft:oak_sapling"),
        )
    });
    let pos = [3, 70, -5];
    t.set(pos, "minecraft:oak_leaves");
    for (tool, range) in [
        (None, 2..=2),
        (Some(keys.flakes[0]), 0..=0),
        (Some(keys.knives[0]), 1..=2),
    ] {
        let mut drops = vec![
            ItemDrop::new(ItemStack::of(sapling), [0.; 3], [0.; 3], 10),
            ItemDrop::new(ItemStack::new(keys.stick, 2).unwrap(), [0.; 3], [0.; 3], 10),
        ];
        if tool.is_some() {
            drops.push(ItemDrop::new(
                ItemStack::of(keys.wood),
                [0.; 3],
                [0.; 3],
                10,
            ));
        }
        let held = tool.map(ItemStack::of);
        harvest(
            &t,
            &mut t.break_at(pos, Some(ALICE), held.as_ref(), &mut drops),
            Some(&keys),
        );
        assert_eq!(drops[0].stack, ItemStack::of(sapling));
        assert_eq!(drops.len(), 1 + usize::from(*range.end() > 0));
        if let Some(wood) = drops.get(1) {
            assert_eq!(wood.stack.item(), keys.wood);
            assert!(range.contains(&wood.stack.count()));
        }
    }
}

#[test]
fn grass_cut_with_a_knife_yields_one_more_fiber_than_with_a_flake() {
    let (keys, mut t) =
        register(|r| (resolve_keys(r), Terrain::new(r, &["minecraft:short_grass"])));
    for (pos, bonus) in [([2, 69, 4], 0), ([-2, 69, 3], 1), ([1, 69, 3], 0)] {
        t.set(pos, "minecraft:short_grass");
        for (item, base) in [(keys.flakes[0], 1), (keys.knives[0], 2)] {
            let mut drops = vec![];
            harvest(
                &t,
                &mut t.break_at(pos, Some(ALICE), Some(&ItemStack::of(item)), &mut drops),
                Some(&keys),
            );
            assert_eq!(drops.len(), 1);
            let d = &drops[0];
            assert_eq!(d.stack, ItemStack::new(keys.fiber, base + bonus).unwrap());
            assert_eq!(d.thrower, Some(ALICE));
            assert_eq!(
                d.position,
                [pos[0] as f64 + 0.5, 69.35, pos[2] as f64 + 0.5]
            );
        }
        let mut drops = vec![];
        harvest(
            &t,
            &mut t.break_at(pos, Some(ALICE), None, &mut drops),
            Some(&keys),
        );
        assert!(drops.is_empty());
    }
}
