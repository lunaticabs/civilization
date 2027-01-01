use super::*;
use crate::test_world::{feature::Terrain, register};

// A five-block rise west from the foot at (-34, -24). Both centre draws
// choose the upper of the two candidate columns in a negative chunk.
fn hillside() -> (Rock, Terrain) {
    register(|r| {
        let mut t = Terrain::new(
            r,
            &[
                "minecraft:stone",
                "minecraft:andesite",
                "minecraft:water",
                "minecraft:oak_planks",
                "minecraft:iron_ore",
                "minecraft:gravel",
            ],
        );
        let rock = Rock {
            air: t.key("minecraft:air"),
            stone: t.key("minecraft:stone"),
            andesite: t.key("minecraft:andesite"),
        };
        t.chunk = ChunkPos::new(-3, -2);
        t.bounds = BoundingBox::new([-48, -64, -32], [-33, 319, -17]);
        t.surface = 74;
        t.heights.insert((-34, -24), 69);
        (rock, t)
    })
}

fn find(rock: Rock, t: &mut Terrain, seed: i32) -> Option<FoundStructure> {
    t.draws = [1, 1, seed].into();
    rock.find_generation_point(t)
}

#[test]
fn starts_need_clearance_a_valid_biome_and_solid_foot_and_back() {
    let (rock, mut t) = hillside();
    let bounds = t.bounds;
    for (min, max, biome, valid) in [
        (67, 77, 69, true),
        (67, 77, 73, true),
        (68, 77, 69, false),
        (67, 76, 69, false),
        (67, 77, 68, false),
        (67, 77, 74, false),
    ] {
        t.bounds.min[1] = min;
        t.bounds.max[1] = max;
        t.biome_y = Some(biome);
        assert_eq!(
            find(rock, &mut t, 0).is_some(),
            valid,
            "{min}..{max}, biome {biome}"
        );
    }
    t.bounds = bounds;
    t.biome_y = None;
    for (foot, back) in [((-34, -24), (-43, -24)), ((-40, -18), (-40, -27))] {
        t.heights.clear();
        t.heights.insert(foot, 69);
        assert!(find(rock, &mut t, 0).is_some());
        for (pos, gap) in [(foot, 0), (back, 0), (back, 4)] {
            let mut layers = vec![NoiseBlock::Solid; 5];
            layers[gap] = NoiseBlock::Water;
            t.columns.insert(pos, NoiseColumn::new(68, layers));
            assert!(find(rock, &mut t, 0).is_none(), "{pos:?} gap {gap}");
            t.columns.clear();
        }
    }
}

#[test]
fn a_saved_den_recreates_the_same_passage_and_resident_inside_the_start_chunk() {
    let (rock, mut t) = hillside();
    let found = find(rock, &mut t, -4).unwrap();
    assert_eq!(found.position, [-40, 69, -24]);
    let [piece] = found.pieces.as_slice() else {
        panic!("expected one shelter")
    };
    let bounds = BoundingBox::new([-46, 68, -30], [-34, 74, -18]);
    assert_eq!(piece.bounding_box(), bounds);
    let mut tag = Compound::default();
    piece.add_additional_save_data(&mut tag);
    assert_eq!(tag[&"inward".into()], Tag::Int(2));
    assert_eq!(tag[&"shape".into()], Tag::Long(-4));
    let loaded = rock.load_piece(&t, &tag).unwrap();
    assert_eq!(loaded.bounding_box(), bounds);
    piece.post_process(&mut t).unwrap();
    assert!(t.blocks.keys().all(|&p| bounds.is_inside(p)));
    for x in -43..=-35 {
        assert_eq!(t.at([x, 68, -24]).block(), t.floor);
        for y in 69..=71 {
            assert_eq!(t.at([x, y, -24]).block(), rock.air);
        }
    }
    let [bear] = t.entities.as_slice() else {
        panic!("expected one resident")
    };
    assert_eq!(
        bear[&"id".into()],
        Tag::String("civilization:brown_bear".into())
    );
    assert_eq!(bear[&"PersistenceRequired".into()], Tag::Byte(1));
    assert_eq!(bear[&"horizon:finalize".into()], Tag::Byte(1));
    let pos = [-41.5_f64, 69., -23.5].map(|v| Tag::Double(v.to_bits()));
    assert_eq!(bear[&"Pos".into()], Tag::List(pos.into()));
    let gate = Tag::String("civilization.den/-35/69/-24/2".into());
    assert_eq!(bear[&"Tags".into()], Tag::List(vec![gate]));
    let edits = std::mem::take(&mut t.blocks);
    let residents = std::mem::take(&mut t.entities);
    loaded.post_process(&mut t).unwrap();
    assert_eq!(t.blocks, edits);
    assert_eq!(t.entities, residents);
    assert!(t.outside.is_empty());
    for (key, bad) in [
        ("inward", Tag::Int(4)),
        ("inward", Tag::Int(-1)),
        ("shape", Tag::Int(-4)),
    ] {
        let mut corrupt = tag.clone();
        corrupt.insert(key.into(), bad);
        assert!(rock.load_piece(&t, &corrupt).is_err());
    }
}

#[test]
fn obstacles_and_gaps_in_the_inner_passage_cancel_the_entire_cut() {
    let (rock, mut t) = hillside();
    let piece = &find(rock, &mut t, 0).unwrap().pieces[0];
    for (pos, id) in [
        ([-42, 68, -24], "minecraft:air"),
        ([-42, 68, -23], "minecraft:oak_planks"),
        ([-42, 69, -24], "minecraft:water"),
        ([-42, 70, -24], "minecraft:iron_ore"),
        ([-42, 71, -24], "minecraft:gravel"),
        ([-42, 69, -24], "minecraft:air"), // A second overhang would block headroom.
    ] {
        t.blocks.clear();
        t.set(pos, id);
        let before = t.blocks.clone();
        piece.post_process(&mut t).unwrap();
        assert_eq!(t.blocks, before, "{id} at {pos:?}");
        assert!(t.entities.is_empty() && t.outside.is_empty());
    }
    // An existing two-high gap is walkable. Leave a missing flank unfilled.
    t.blocks.clear();
    t.set([-42, 69, -24], "minecraft:air");
    t.set([-42, 70, -24], "minecraft:air");
    t.set([-42, 68, -23], "minecraft:air");
    piece.post_process(&mut t).unwrap();
    assert_eq!(t.entities.len(), 1);
    assert!(!t.blocks.contains_key(&[-42, 69, -23]));
}

#[test]
fn eight_covered_columns_are_needed_to_carve_a_room_with_a_stable_roof() {
    let (rock, mut t) = hillside();
    let piece = &find(rock, &mut t, 0).unwrap().pieces[0];
    // At placement the rest of the hill is too thin to leave a roof.
    t.surface = 71;
    for x in -41..=-40 {
        for z in -25..=-23 {
            t.heights.insert((x, z), 74);
        }
    }
    t.heights.insert((-42, -24), 74);
    piece.post_process(&mut t).unwrap();
    assert!(t.blocks.is_empty() && t.entities.is_empty());
    t.heights.insert((-42, -25), 74);
    piece.post_process(&mut t).unwrap();
    assert_eq!(t.entities.len(), 1);
    assert_eq!(t.at([-40, 71, -24]).block(), rock.air);
    assert!([rock.stone, rock.andesite].contains(&t.at([-40, 72, -24]).block()));
}

#[test]
fn residents_need_a_completed_shelter_and_the_occupied_seed() {
    let (rock, mut t) = hillside();
    for (seed, foot, mouth) in [
        (0, (-34, -24), [-35, 69, -24]),
        (1, (-40, -18), [-40, 69, -19]),
        (2, (-46, -24), [-45, 69, -24]),
        (3, (-40, -30), [-40, 69, -29]),
    ] {
        t.heights.clear();
        t.heights.insert(foot, 69);
        let piece = &find(rock, &mut t, seed).unwrap().pieces[0];
        piece.post_process(&mut t).unwrap();
        assert_eq!(t.at(mouth).block(), rock.air);
        assert_eq!(t.entities.len(), usize::from(seed == 0));
        t.blocks.clear();
        t.entities.clear();
    }
    let occupied = &find(rock, &mut t, 0).unwrap().pieces[0];
    t.reject = Some([-40, 69, -24]);
    occupied.post_process(&mut t).unwrap();
    assert!(t.entities.is_empty());
    assert!(t.outside.is_empty());
}
