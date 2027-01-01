use super::*;
use crate::test_world::{feature::Terrain, register};

fn fixture() -> (Wild, Terrain) {
    register(|r| {
        (
            Wild::new(r),
            Terrain::new(
                r,
                &[
                    "minecraft:water",
                    "minecraft:birch_log",
                    "minecraft:spruce_log",
                    "minecraft:stone",
                    CAT,
                    STEM,
                    FUNGUS,
                    ROT,
                ],
            ),
        )
    })
}

#[test]
fn restored_deadwood_at_the_uphill_limit_includes_its_mushroom_in_the_piece() {
    let (wild, mut t) = fixture();
    let piece = Patch {
        wild,
        site: Site::Wood,
        pos: [8, 69, 8],
        seed: 1,
    };
    let mut tag = Compound::default();
    piece.add_additional_save_data(&mut tag);
    let restored = wild.load_piece(&t, &tag).unwrap();
    t.surface = 72;
    restored.post_process(&mut t).unwrap();
    for y in 72..=73 {
        assert_eq!(t.at([8, y, 8]).block(), wild.rot);
    }
    assert_eq!(t.at([8, 74, 8]).block(), wild.mushroom);
    let bounds = restored.bounding_box();
    for p in t.blocks.keys() {
        assert!(bounds.is_inside(*p), "{p:?} outside {bounds:?}");
    }
    tag.remove(&"seed".into());
    assert!(wild.load_piece(&t, &tag).is_err());
}

#[test]
fn fungus_stumps_require_dry_land_and_search_the_whole_downhill_edge() {
    let (wild, mut t) = fixture();
    t.chunk = ChunkPos::new(0, 0);
    t.structure_config = Tag::compound([("habitat", Tag::String("tinder_fungus".into()))]);
    t.ground = NoiseBlock::Water;
    assert!(wild.find_generation_point(&mut t).is_none());
    t.ground = NoiseBlock::Solid;
    let found = wild.find_generation_point(&mut t).unwrap();
    let piece = &found.pieces[0];
    assert_eq!(found.position, [8, 69, 8]);
    // The centre is too high and the surrounding floor is player-built.
    // The one usable patch is three blocks down in the north-west corner.
    t.surface = 66;
    t.floor = t.key("minecraft:birch_log");
    t.heights.insert((8, 8), 73);
    t.set([8, 72, 8], "minecraft:dirt");
    t.set([5, 65, 5], "minecraft:dirt");
    piece.post_process(&mut t).unwrap();
    assert_eq!(t.at([5, 66, 5]).block(), wild.rot);
    assert_eq!(t.at([5, 66, 4]).block(), wild.fungus);
    assert_eq!(t.at([5, 67, 5]).block(), t.key("minecraft:air"));
    assert_eq!(t.at([8, 73, 8]).block(), t.key("minecraft:air"));
    assert!(piece.bounding_box().is_inside([5, 66, 4]));
}

#[test]
fn the_shoreline_anchor_is_the_first_shallow_water_cell_inside_its_chunk() {
    use NoiseBlock::{Air, Solid, Water};
    let (wild, mut t) = fixture();
    t.chunk = ChunkPos::new(-1, 1);
    t.structure_config = Tag::compound([("habitat", Tag::String("cattail".into()))]);
    assert!(wild.find_generation_point(&mut t).is_none());
    for x in -9..=-5 {
        t.columns.insert(
            (x, 24),
            NoiseColumn::new(66, vec![Solid, Water, Water, Air]),
        );
    }
    t.biome_y = Some(72);
    assert!(wild.find_generation_point(&mut t).is_none());
    for biome in [67, 71] {
        t.biome_y = Some(biome);
        let found = wild.find_generation_point(&mut t).unwrap();
        assert_eq!(found.position, [-9, 69, 24]);
        let bounds = found.pieces[0].bounding_box();
        assert_eq!(bounds.min, [-16, 67, 16]);
        assert_eq!(bounds.max, [-1, 70, 31]);
    }
    t.columns.clear();
    for z in 18..=22 {
        t.columns
            .insert((-8, z), NoiseColumn::new(67, vec![Solid, Water, Air]));
    }
    assert_eq!(
        wild.find_generation_point(&mut t).unwrap().position,
        [-8, 69, 22]
    );
}

#[test]
fn reeds_bridge_adjacent_depths_but_skip_deep_water_and_obstructed_heads() {
    let (wild, mut t) = fixture();
    let piece = Patch {
        wild,
        site: Site::Shore,
        pos: [8, 69, 8],
        seed: 0,
    };
    t.bounds = piece.bounding_box();
    for (x, depth) in [(7, 1), (8, 2), (9, 3), (6, 1), (5, 1)] {
        for h in 1..=depth {
            t.set([x, 69 - h, 8], "minecraft:water");
        }
    }
    t.set([6, 70, 8], "minecraft:stone");
    t.set([5, 69, 8], "minecraft:stone");
    piece.post_process(&mut t).unwrap();
    assert!(t.outside.is_empty());
    for (x, y, stage) in [(7, 68, "root"), (8, 67, "root"), (8, 68, "stem")] {
        let stem = t.at([x, y, 8]);
        assert_eq!(stem.block(), wild.stem);
        assert_eq!(t.state_property(stem, "stage"), Some(stage));
        assert_eq!(t.state_property(stem, "waterlogged"), Some("true"));
    }
    for x in [7, 8] {
        for (y, stage) in [(69, "base"), (70, "ripe")] {
            let plant = t.at([x, y, 8]);
            assert_eq!(plant.block(), wild.cat);
            assert_eq!(t.state_property(plant, "stage"), Some(stage));
        }
    }
    for x in [5, 6, 9] {
        assert_eq!(t.at([x, 68, 8]).block(), wild.water);
    }
}

#[test]
fn fungus_attaches_to_the_lowest_open_side_of_a_standing_host() {
    for (log, height, ok) in [
        ("minecraft:birch_log", 3, false),
        ("minecraft:spruce_log", 5, false),
        ("minecraft:birch_log", 4, true),
        ("minecraft:birch_log", 8, true),
    ] {
        let (wild, mut t) = fixture();
        t.heights.insert((4, 2), 69 + height);
        for y in 69..69 + height {
            t.set([4, y, 2], log);
        }
        t.set([4, 70, 1], "minecraft:stone");
        t.draws.extend([7, 5, 0]);
        assert_eq!(wild.place(&mut t, [3, 0, 3]).unwrap(), ok);
        assert_eq!(t.at([4, 70, 1]).block(), t.key("minecraft:stone"));
        if ok {
            let cap = t.at([5, 70, 2]);
            assert_eq!(cap.block(), wild.fungus);
            assert_eq!(t.state_property(cap, "facing"), Some("east"));
        }
    }
}
