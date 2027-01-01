use super::*;
use crate::test_world::{feature::Terrain, register};

#[test]
fn underwater_stems_keep_water_and_only_rotted_logs_occlude_their_neighbours() {
    let mut list = vec![];
    blocks(&mut BlocksEvent { blocks: &mut list });
    assert_eq!(list.len(), 5);
    for block in list {
        let solid = block.id == ROT;
        let wet = block.id == STEM;
        assert!(block.properties.hardness.is_some_and(|h| h > 0. && h < 1.));
        if let Some(stage) = match block.id.as_str() {
            STEM => Some("root"),
            CAT => Some("base"),
            _ => None,
        } {
            assert_eq!(
                block.default_state.get("stage").map(String::as_str),
                Some(stage)
            );
        }
        assert_eq!(block.properties.occludes, Some(solid));
        assert_eq!(block.properties.replaceable, Some(false));
        assert_eq!(block.properties.requires_tool, Some(false));
        assert_eq!(block.properties.push_reaction, Some(PushReaction::Popped));
        assert_eq!(
            block.default_state.get("waterlogged").map(String::as_str),
            wet.then_some("true")
        );
        assert_eq!(
            block.template,
            if wet {
                "minecraft:mangrove_roots"
            } else if solid {
                "minecraft:oak_planks"
            } else {
                "minecraft:moss_carpet"
            }
        );
        if !solid {
            assert!(block.collision_shapes.unwrap().default.unwrap().is_empty());
        }
    }
}

#[test]
fn fungus_hitboxes_rotate_to_the_supporting_face_and_remain_inside_the_block() {
    let mut list = vec![];
    blocks(&mut BlocksEvent { blocks: &mut list });
    let outline = list
        .iter()
        .find(|b| b.id == FUNGUS)
        .unwrap()
        .shapes
        .as_ref()
        .unwrap();
    // The back of the cap is flush with the log, opposite the facing.
    for (facing, axis, edge) in [
        ("north", 5, 1.),
        ("south", 2, 0.),
        ("east", 0, 0.),
        ("west", 3, 1.),
    ] {
        let boxes = &outline.values[facing];
        assert!(boxes.iter().any(|b| b[axis] == edge));
        for b in boxes {
            assert!(b.iter().all(|v| (0.0..=1.0).contains(v)), "{facing} {b:?}");
            assert!((0..3).all(|i| b[i] < b[i + 3]));
        }
    }
}

fn terrain() -> Terrain {
    register(|r| {
        Terrain::new(
            r,
            &[
                STEM,
                CAT,
                FUNGUS,
                BRANCH,
                "minecraft:water",
                "minecraft:birch_log",
            ],
        )
    })
}
fn update(
    world: &mut Terrain,
    state: BlockState,
    direction: Direction,
    neighbour: BlockState,
) -> Option<BlockState> {
    world.update(&Attached, state, direction, neighbour)
}

#[test]
fn missing_cattail_links_restore_water_below_the_waterline_and_air_above() {
    let mut w = terrain();
    let air = w.state(w.key("minecraft:air"));
    let water = w.state(w.key("minecraft:water"));
    let stage = |id, name| w.state_with(w.key(id), &[("stage", name)]);
    let root = stage(STEM, "root");
    let stem = stage(STEM, "stem");
    let base = stage(CAT, "base");
    let ripe = stage(CAT, "ripe");
    let picked = stage(CAT, "picked");
    let soil = w.state(w.floor);
    for (part, side, support, lost) in [
        (root, Direction::Down, soil, water),
        (root, Direction::Up, base, water),
        (root, Direction::Up, stem, water),
        (stem, Direction::Down, root, water),
        (stem, Direction::Up, base, water),
        (base, Direction::Down, root, air),
        (base, Direction::Down, stem, air),
        (base, Direction::Up, ripe, air),
        (base, Direction::Up, picked, air),
        (ripe, Direction::Down, base, air),
        (picked, Direction::Down, base, air),
    ] {
        assert_eq!(update(&mut w, part, side, support), None);
        assert_eq!(
            update(&mut w, part, side, air),
            Some(lost),
            "{part:?} {side:?}"
        );
        assert_eq!(update(&mut w, part, Direction::East, air), None);
    }
    assert_eq!(update(&mut w, root, Direction::Up, ripe), Some(water));
    assert_eq!(update(&mut w, base, Direction::Down, ripe), Some(air));
    assert_eq!(update(&mut w, base, Direction::Up, stem), Some(air));
}

#[test]
fn fungus_checks_the_log_behind_it_and_branches_check_only_the_ground() {
    let mut w = terrain();
    let air = w.state(w.key("minecraft:air"));
    let log = w.state(w.key("minecraft:birch_log"));
    let branch = w.state(w.key(BRANCH));
    for (name, side) in [
        ("north", Direction::South),
        ("south", Direction::North),
        ("west", Direction::East),
        ("east", Direction::West),
    ] {
        let cap = w.state_with(w.key(FUNGUS), &[("facing", name)]);
        assert_eq!(update(&mut w, cap, side, log), Some(cap));
        for d in Direction::ALL {
            assert_eq!(
                update(&mut w, cap, d, air),
                Some(if d == side { air } else { cap })
            );
        }
    }
    assert_eq!(update(&mut w, branch, Direction::Down, log), None);
    for d in Direction::ALL {
        assert_eq!(
            update(&mut w, branch, d, air),
            (d == Direction::Down).then_some(air)
        );
    }
}
