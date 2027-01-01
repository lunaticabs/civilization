use super::*;
use crate::test_world::{feature::Terrain, register};

const ROOT: Pos = [-1, 69, 15];

fn oak(height: usize) -> (Forest, Terrain) {
    let (forest, mut w) = register(|r| {
        let w = Terrain::new(
            r,
            &[
                YOUNG,
                SMALL,
                crate::tinder::BRANCH,
                "minecraft:oak_log",
                "minecraft:oak_leaves",
                "minecraft:bee_nest",
            ],
        );
        (
            Forest {
                air: w.key("minecraft:air"),
                young: w.key(YOUNG),
                small: w.key(SMALL),
                branch: w.key(crate::tinder::BRANCH),
            },
            w,
        )
    });
    let [x, top, z] = up(ROOT, height);
    w.heights.insert((x, z), top);
    let wood = w.state_with(w.key("minecraft:oak_log"), &[("axis", "y")]);
    for i in 0..height {
        w.blocks.insert(up(ROOT, i), wood);
    }
    for dx in -1_i32..=1 {
        for dz in -1_i32..=1 {
            let d = (1 + dx.abs() + dz.abs()).to_string();
            let leaf = w.state_with(
                w.key("minecraft:oak_leaves"),
                &[
                    ("persistent", "false"),
                    ("waterlogged", "false"),
                    ("distance", &d),
                ],
            );
            w.blocks.insert([x + dx, top, z + dz], leaf);
        }
    }
    (forest, w)
}

#[test]
fn negative_chunk_edge_trees_keep_their_species_and_replace_only_the_selected_stage() {
    for (roll, stage, parts) in [
        (0, YOUNG, YOUNG_PARTS),
        (1, SMALL, SMALL_PARTS),
        (3, SMALL, SMALL_PARTS),
        (4, "", &[]),
    ] {
        let (forest, mut w) = oak(4);
        let before = w.blocks.clone();
        w.draws = [roll, 0].into();
        let changed = forest.place(&mut w, [-8, 0, 9]).unwrap();
        assert_eq!(changed, !parts.is_empty());
        if !changed {
            assert_eq!(w.blocks, before);
            continue;
        }
        for (i, &part) in parts.iter().enumerate() {
            let cell = w.at(up(ROOT, i));
            assert_eq!(w.state_block(cell), Some(stage));
            assert_eq!(w.state_property(cell, "part"), Some(part));
            assert_eq!(w.state_property(cell, "form"), Some("oak"));
        }
        let air = w.key("minecraft:air");
        for pos in before.keys() {
            if pos[1] >= 69 + parts.len() as i32 {
                assert_eq!(w.at(*pos).block(), air, "{pos:?}");
            }
        }
    }
}

#[test]
fn protect_the_whole_tree_if_a_single_cell_is_unsafe_or_out_of_bounds() {
    for hazard in [
        "boundary",
        "nest",
        "persistent",
        "waterlogged",
        "horizontal",
    ] {
        let (forest, mut w) = oak(4);
        match hazard {
            "boundary" => w.bounds.max[0] = -1, // The trunk fits, the crown does not.
            "nest" => w.set([-2, 70, 15], "minecraft:bee_nest"),
            "horizontal" => {
                let log = w.state_with(w.key("minecraft:oak_log"), &[("axis", "x")]);
                w.blocks.insert(up(ROOT, 3), log);
            }
            property => {
                let leaf = w.at(up(ROOT, 4)).with(&w, property, "true").unwrap();
                w.blocks.insert(up(ROOT, 4), leaf);
            }
        }
        let before = w.blocks.clone();
        assert!(!forest.place(&mut w, ROOT).unwrap(), "{hazard}");
        assert_eq!(w.blocks, before, "{hazard}");
        assert!(w.outside.is_empty());
    }
}

#[test]
fn trunk_height_and_branch_placement_obey_their_worldgen_limits() {
    for (height, allowed) in [(3, false), (4, true), (24, true), (25, false)] {
        let (_, mut w) = oak(height);
        assert_eq!(
            trunk(&mut w, -1, 15).map(|t| t.height),
            allowed.then_some(height)
        );
    }
    let (forest, mut w) = oak(4);
    // Keep the adult. Try neighbouring chunks, the trunk itself, then
    // columns three and two blocks above the root.
    w.draws = [4, 1, 4, 3, 3, 4, 3, 3, 2, 3, 3, 1].into();
    w.heights.insert((-2, 15), 72);
    w.heights.insert((-1, 13), 71);
    assert!(forest.place(&mut w, ROOT).unwrap());
    assert_eq!(w.at([-1, 71, 13]).block(), forest.branch);
    assert!(w.draws.is_empty());
}
