use super::*;
use crate::test_world::{ALICE, feature::Terrain, register};
#[test]
fn harvest_requires_the_right_tool() {
    for n in 0..5 {
        assert!(!yields(Bush, true, false, n));
        assert!(!yields(Root, false, true, n));
        assert!(yields(Root, true, false, n));
        assert!(yields(Clam, true, false, n));
        assert!(!yields(Clam, false, false, n));
        assert!(yields(Litter, false, true, n));
    }
    assert_eq!((0..5).filter(|&n| yields(Clam, false, true, n)).count(), 1);
}
#[test]
fn only_seven_bushes_regrow() {
    let mut declared = vec![];
    blocks(&mut BlocksEvent {
        blocks: &mut declared,
    });
    assert_eq!(declared.len(), 13);
    assert_eq!(
        declared
            .iter()
            .filter(|b| b.properties.random_ticks.is_some())
            .count(),
        7
    );
    for (b, s) in declared.iter().zip(SITES) {
        let hardness = b.properties.hardness.unwrap();
        assert_eq!(hardness > 1., matches!(s.kind, Clam | Root));
        assert_eq!(b.properties.occludes, Some(false));
        assert_eq!(b.properties.replaceable, Some(false));
        assert_eq!(b.properties.requires_tool, Some(false));
        assert_eq!(b.properties.push_reaction, Some(PushReaction::Popped));
        assert_eq!(b.template == "minecraft:mangrove_roots", s.kind == Clam);
        assert_eq!(b.default_state.contains_key("fruited"), s.kind == Bush);
        assert_eq!(b.default_state.contains_key("waterlogged"), s.kind == Clam);
        assert!(s.food == "bitumen" || FOODS.iter().any(|f| f.0 == s.food));
    }
}

#[test]
fn harvesting_filters_only_the_replaced_vanilla_drop() {
    const MELON: &str = "minecraft:melon";
    const SLICE: &str = "minecraft:melon_slice";
    const CATTAIL: &str = "civilization:cattail";
    const HEAD: &str = "civilization:cattail_head";
    let (keys, mut t, other) = register(|r| {
        (
            resolve_keys(r),
            Terrain::new(
                r,
                &[
                    MELON,
                    CATTAIL,
                    "minecraft:oak_leaves",
                    "minecraft:short_grass",
                    "minecraft:sweet_berry_bush",
                ],
            ),
            r.item_key("minecraft:stick"),
        )
    });
    let pos = [-8, 69, 3];
    let player = Some(ALICE);
    for (block, item, tool, breaker, keep) in [
        (MELON, "minecraft:apple", Some(FLAKE_IDS[0]), player, true),
        (MELON, SLICE, None, player, false),
        (MELON, SLICE, Some(STICK), player, false),
        (MELON, SLICE, Some(KNIFE_IDS[0]), player, true),
        (MELON, SLICE, Some(FLAKE_IDS[0]), player, true),
        ("minecraft:oak_leaves", "minecraft:apple", None, None, false),
        (
            "minecraft:short_grass",
            "minecraft:wheat_seeds",
            None,
            player,
            false,
        ),
        (
            "minecraft:sweet_berry_bush",
            "minecraft:sweet_berries",
            None,
            player,
            false,
        ),
        (CATTAIL, HEAD, None, player, true),
        (CATTAIL, HEAD, None, None, false),
    ] {
        t.set(pos, block);
        let held = tool.map(|k| ItemStack::of(keys[k]));
        let mut drops = [other, keys[item]]
            .map(|k| ItemDrop::new(ItemStack::of(k), [0.; 3], [0.; 3], 10))
            .to_vec();
        harvest(
            &t,
            &mut t.break_at(pos, breaker, held.as_ref(), &mut drops),
            |id| keys.get(id).copied(),
        );
        assert_eq!(drops.len(), 1 + usize::from(keep), "{block} {tool:?}");
        assert_eq!(drops[0].stack, ItemStack::of(other));
        if keep {
            assert_eq!(drops[1].stack, ItemStack::of(keys[item]));
        }
    }
}

#[test]
fn digging_pays_once_at_the_root_and_only_to_a_breaker() {
    const STEM: &str = "civilization:cattail_stem";
    const BED: &str = "civilization:river_clam_bed";
    const YAM: &str = "civilization:wild_yam_plant";
    let (keys, mut t) = register(|r| (resolve_keys(r), Terrain::new(r, &[STEM, BED, YAM])));
    let player = Some(ALICE);
    let clam = Some("river_clam");
    for (x, block, stage, tool, breaker, food) in [
        (
            1,
            STEM,
            "root",
            Some(STICK),
            player,
            Some("cattail_rhizome"),
        ),
        (1, STEM, "stem", Some(HARD), player, None),
        (1, STEM, "root", None, player, None),
        (1, YAM, "", Some(HARD), player, Some("wild_yam")),
        (1, YAM, "", Some(HARD), None, None),
        (1, BED, "", None, player, clam),
        (1, BED, "", Some(KNIFE_IDS[0]), player, None),
        (0, BED, "", None, player, None),
        (0, BED, "", Some(STICK), player, clam),
    ] {
        let pos = [x, 69, 0];
        let props = [("stage", stage)];
        t.blocks.insert(
            pos,
            t.state_with(t.key(block), if stage.is_empty() { &[] } else { &props }),
        );
        let held = tool.map(|k| ItemStack::of(keys[k]));
        let mut drops = vec![];
        harvest(
            &t,
            &mut t.break_at(pos, breaker, held.as_ref(), &mut drops),
            |id| keys.get(id).copied(),
        );
        assert_eq!(
            drops.len(),
            usize::from(food.is_some()),
            "{block} {stage} {tool:?}"
        );
        if let Some(food) = food {
            assert_eq!(drops[0].stack, ItemStack::of(keys[food]));
            assert_eq!(drops[0].position, [x as f64 + 0.5, 69.3, 0.5]);
        }
    }
}

#[test]
fn grubs_require_a_successful_punkwood_harvest_at_a_fertile_log() {
    let (keys, mut t) = register(|r| {
        (
            resolve_keys(r),
            Terrain::new(r, &["civilization:rotted_log"]),
        )
    });
    let punkwood = keys["civilization:punkwood"];
    for (z, wood, grub) in [(-4, true, true), (-4, false, false), (-5, true, false)] {
        let pos = [-3, 69, z];
        t.set(pos, "civilization:rotted_log");
        let mut drops = vec![];
        if wood {
            drops.push(ItemDrop::new(ItemStack::of(punkwood), [0.; 3], [0.; 3], 10));
        }
        harvest(
            &t,
            &mut t.break_at(pos, Some(ALICE), None, &mut drops),
            |id| keys.get(id).copied(),
        );
        assert_eq!(drops.len(), usize::from(wood) + usize::from(grub));
        if wood {
            assert_eq!(drops[0].stack, ItemStack::of(punkwood));
        }
        if grub {
            assert_eq!(drops[1].stack, ItemStack::of(keys["wood_grub"]));
        }
    }
}

fn terrain() -> (Patch, Patch, Terrain) {
    register(|r| {
        let site = |food: &str| SITES.iter().find(|s| s.food == food).unwrap();
        let bed = Patch::new(r, site("river_clam"));
        let cone = Patch::new(r, site("pine_cone"));
        (
            bed,
            cone,
            Terrain::new(
                r,
                &[
                    "minecraft:water",
                    "minecraft:mud",
                    "minecraft:snow",
                    "minecraft:stone",
                    "minecraft:spruce_leaves",
                    "minecraft:oak_leaves",
                ],
            ),
        )
    })
}

#[test]
fn shellfish_settle_on_the_bottom_of_one_or_two_blocks_of_water() {
    for (depth, soil, ok) in [
        (0, "minecraft:mud", false),
        (1, "minecraft:mud", true),
        (2, "minecraft:mud", true),
        (3, "minecraft:mud", false),
        (1, "minecraft:stone", false),
    ] {
        let (bed, _, mut t) = terrain();
        t.floor = t.key("minecraft:stone");
        t.draws.extend([4, 4]);
        for dy in 1..=depth {
            t.set([4, 69 - dy, 7], "minecraft:water");
        }
        t.set([4, 68 - depth, 7], soil);
        assert_eq!(bed.place(&mut t, [4, 0, 7]).unwrap(), ok, "{depth} {soil}");
        assert_eq!(t.at([4, 69 - depth, 7]).block() == bed.plant, ok);
        if depth == 2 {
            assert_eq!(t.at([4, 68, 7]).block(), bed.water);
        }
    }
}

#[test]
fn cones_need_spruce_cover_and_replace_snow_but_never_occupied_blocks() {
    let (_, cone, mut t) = terrain();
    for (x, cover, h, at) in [
        (-4, "minecraft:oak_leaves", 3, "minecraft:air"),
        (-3, "minecraft:spruce_leaves", 13, "minecraft:air"),
        (-2, "minecraft:spruce_leaves", 12, "minecraft:snow"),
        (-1, "minecraft:spruce_leaves", 3, "minecraft:stone"),
        (0, "minecraft:spruce_leaves", 3, "minecraft:air"),
        (1, "minecraft:spruce_leaves", 3, "minecraft:air"),
        (2, "minecraft:spruce_leaves", 3, "minecraft:air"),
        (3, "minecraft:spruce_leaves", 3, "minecraft:air"),
    ] {
        t.set([x, 69 + h, 1], cover);
        t.set([x, 69, 1], at);
        t.draws.extend([x + 4, 5]);
    }
    t.reject = Some([0, 69, 1]);
    assert!(cone.place(&mut t, [0, 0, 0]).unwrap());
    assert_eq!(
        (-4..=3)
            .filter(|&x| t.at([x, 69, 1]).block() == cone.plant)
            .collect::<Vec<_>>(),
        [-2, 1, 2]
    );
    assert_eq!(t.at([-1, 69, 1]).block(), t.key("minecraft:stone"));
}

#[test]
fn a_displaced_clam_bed_leaves_water_and_a_displaced_plant_leaves_air() {
    let (bed, cone, mut t) = terrain();
    let air = t.state(t.key("minecraft:air"));
    let dirt = t.state(t.key("minecraft:dirt"));
    let water = t.state(bed.water);
    for (patch, after) in [(bed, water), (cone, air)] {
        let state = t.state(patch.plant);
        let part = Plant(patch.kind);
        assert_eq!(t.update(&part, state, Direction::Down, dirt), None);
        assert_eq!(t.update(&part, state, Direction::Down, air), Some(after));
        assert_eq!(t.update(&part, state, Direction::East, air), None);
    }
}
