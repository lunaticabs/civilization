use super::*;
use crate::test_world::{feature::Terrain, register};
use mod_api::{ChunkPos, LevelHost, NoiseBlock, serde_json};

fn fixture() -> (RubbleOutcropStructure, Terrain) {
    register(|r| {
        let structure = RubbleOutcropStructure::new(r);
        let mut world = Terrain::new(
            r,
            &[
                "minecraft:water",
                "minecraft:oak_planks",
                "minecraft:red_terracotta",
                "minecraft:red_glazed_terracotta",
                "minecraft:stone",
                "minecraft:tuff",
                "minecraft:obsidian",
                "minecraft:gravel",
                "minecraft:calcite",
                "minecraft:sandstone",
                "minecraft:basalt",
            ],
        );
        world.structure_config = Tag::compound([("rock", Tag::String("flint".into()))]);
        (structure, world)
    })
}

fn save(piece: &dyn StructurePiece) -> Compound {
    let mut tag = Compound::default();
    piece.add_additional_save_data(&mut tag);
    tag
}

#[test]
fn shipped_structures_generate_their_own_resources_and_round_trip_across_chunks() {
    let (structure, mut world) = fixture();
    world.chunk = ChunkPos::new(-2, 1);
    for (rock, name, core, low, high) in [
        (RockKind::Obsidian, "obsidian", "minecraft:obsidian", 3, 4),
        (RockKind::Flint, "flint", "minecraft:gravel", 1, 2),
        (RockKind::Pyrite, "pyrite", "minecraft:tuff", 1, 2),
        (RockKind::Limestone, "limestone", "minecraft:calcite", 2, 3),
        (
            RockKind::Sandstone,
            "sandstone",
            "minecraft:sandstone",
            2,
            3,
        ),
        (RockKind::Basalt, "basalt", "minecraft:basalt", 3, 4),
    ] {
        let path = format!("data/civilization/worldgen/structure/{name}_outcrop.json");
        let file: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(file["type"], RUBBLE_OUTCROP_TYPE_ID);
        world.structure_config =
            Tag::compound([("rock", Tag::String(file["rock"].as_str().unwrap().into()))]);
        let palette = structure.palettes[&rock];
        assert_eq!(palette.core, world.key(core));
        assert_eq!(
            rock.rubble_block_id(),
            format!("civilization:{name}_rubble")
        );
        for (draws, x, z, radius, height) in [
            ([0, 0, 0, 0, -12], -27, 21, 5, low),
            ([6, 6, 1, 1, -12], -21, 27, 6, high),
        ] {
            world.draws = draws.into();
            let found = structure.find_generation_point(&mut world).unwrap();
            assert_eq!(found.position, [x, 69, z]);
            assert_eq!(found.pieces.len(), 1);
            let piece = &found.pieces[0];
            assert_eq!(
                piece.bounding_box(),
                BoundingBox::new(
                    [x - radius, 62, z - radius],
                    [x + radius, 74 + height, z + radius]
                )
            );
            let saved = save(piece.as_ref());
            let expected = Tag::compound([
                ("rock", Tag::String(name.into())),
                ("ox", Tag::Int(x)),
                ("oy", Tag::Int(69)),
                ("oz", Tag::Int(z)),
                ("height", Tag::Int(height)),
                ("core_r", Tag::Int(radius - 3)),
                ("apron_r", Tag::Int(radius)),
                ("salt", Tag::Long(-12)),
            ]);
            assert_eq!(Tag::Compound(saved.clone()), expected);
            let loaded = structure.load_piece(&world, &saved).unwrap();
            assert_eq!(loaded.bounding_box(), piece.bounding_box());
            world.blocks.clear();
            piece.post_process(&mut world).unwrap();
            let whole = std::mem::take(&mut world.blocks);
            assert!(whole.values().any(|b| b.block() == palette.rubble));
            assert!(whole.values().any(|b| b.block() == palette.core));
            let bounds = world.bounds;
            for x0 in [-48, -32, -16] {
                for z0 in [0, 16, 32] {
                    world.bounds = BoundingBox::new([x0, -64, z0], [x0 + 15, 319, z0 + 15]);
                    loaded.post_process(&mut world).unwrap();
                }
            }
            assert_eq!(world.blocks, whole, "{name}");
            assert!(world.outside.is_empty());
            world.bounds = bounds;
        }
    }
}

#[test]
fn starts_require_a_known_rock_solid_land_clearance_and_the_right_biome() {
    let (structure, mut world) = fixture();
    let starts = |w: &mut Terrain| structure.find_generation_point(w).is_some();
    for (sea, y, expected) in [
        (63, 63, false),
        (63, 64, true),
        (-64, -60, false),
        (-64, -59, true),
        (63, 306, true),
        (63, 307, false),
    ] {
        world.sea = sea;
        world.surface = y;
        assert_eq!(starts(&mut world), expected, "sea {sea}, y {y}");
    }
    world.surface = 69;
    for block in [NoiseBlock::Water, NoiseBlock::Lava, NoiseBlock::Air] {
        world.ground = block;
        assert!(!starts(&mut world));
    }
    world.ground = NoiseBlock::Solid;
    for (y, expected) in [(64, false), (65, true), (73, true), (74, false)] {
        world.biome_y = Some(y);
        assert_eq!(starts(&mut world), expected);
    }
    world.biome_y = None;
    for cfg in [
        Tag::Compound(Compound::default()),
        Tag::compound([("rock", Tag::Int(1))]),
        Tag::compound([("rock", Tag::String("marble".into()))]),
    ] {
        world.structure_config = cfg;
        assert!(!starts(&mut world));
    }
}

#[test]
fn malformed_or_unbounded_pieces_cannot_be_loaded() {
    let (structure, mut world) = fixture();
    let found = structure.find_generation_point(&mut world).unwrap();
    let saved = save(found.pieces[0].as_ref());
    for name in [
        "ox", "oy", "oz", "core_r", "apron_r", "height", "rock", "salt",
    ] {
        let mut partial = saved.clone();
        partial.remove(&name.into());
        assert!(structure.load_piece(&world, &partial).is_err(), "{name}");
    }
    for (name, value) in [
        ("rock", Tag::String("marble".into())),
        ("salt", Tag::Int(123)),
        ("core_r", Tag::Int(0)),
        ("core_r", Tag::Int(7)),
        ("apron_r", Tag::Int(1)),
        ("apron_r", Tag::Int(11)),
        ("height", Tag::Int(0)),
        ("height", Tag::Int(9)),
    ] {
        let mut invalid = saved.clone();
        invalid.insert(name.into(), value);
        assert!(structure.load_piece(&world, &invalid).is_err(), "{name}");
    }
    for (core, apron, height) in [(1, 1, 1), (6, 10, 8)] {
        let mut valid = saved.clone();
        valid.insert("core_r".into(), Tag::Int(core));
        valid.insert("apron_r".into(), Tag::Int(apron));
        valid.insert("height".into(), Tag::Int(height));
        let loaded = structure.load_piece(&world, &valid).unwrap();
        assert_eq!(save(loaded.as_ref()), valid);
    }
}

fn flint(world: &mut Terrain, structure: &RubbleOutcropStructure) -> Arc<dyn StructurePiece> {
    world.draws = [3, 3, 1, 1, 12345].into();
    let found = structure.find_generation_point(world).unwrap();
    assert_eq!(found.position, [8, 69, 8]);
    found.pieces[0].clone()
}

#[test]
fn slope_cutoff_follows_each_column_and_roots_extend_three_blocks_into_supported_ground() {
    let (structure, mut world) = fixture();
    let piece = flint(&mut world, &structure);
    for delta in [-5, -4, 0, 4, 5] {
        world.blocks.clear();
        world.heights.insert((8, 8), 69 + delta);
        piece.post_process(&mut world).unwrap();
        let base = world
            .blocks
            .keys()
            .filter(|p| p[0] == 8 && p[2] == 8)
            .map(|p| p[1])
            .min();
        assert_eq!(base, (delta.abs() <= 4).then_some(66 + delta));
    }
    world.heights.clear();
    for (ground, valid) in [
        ("minecraft:stone", true),
        ("minecraft:red_terracotta", true),
        ("minecraft:red_glazed_terracotta", false),
        ("minecraft:water", false),
        ("minecraft:oak_planks", false),
    ] {
        world.blocks.clear();
        world.floor = world.key(ground);
        piece.post_process(&mut world).unwrap();
        assert_eq!(!world.blocks.is_empty(), valid, "{ground}");
    }
}

#[test]
fn saved_flint_landmark_has_exposed_piles_that_never_replace_obstructions() {
    let (structure, mut world) = fixture();
    let piece = flint(&mut world, &structure);
    piece.post_process(&mut world).unwrap();
    let palette = structure.palettes[&RockKind::Flint];
    // These visible deposits belong to the same saved piece. Generating a
    // neighbouring chunk after a reload must not move or reroll its resources.
    for (pos, count, facing) in [
        ([2, 69, 6], "1", "south"),
        ([4, 69, 9], "2", "north"),
        ([8, 71, 8], "2", "east"),
        ([9, 72, 8], "3", "east"),
        ([11, 69, 9], "2", "north"),
    ] {
        let pile = world.at(pos);
        assert_eq!(pile.block(), palette.rubble);
        assert_eq!(world.state_property(pile, "count"), Some(count));
        assert_eq!(world.state_property(pile, "facing"), Some(facing));
    }
    assert_eq!(world.at([9, 69, 3]).block(), palette.pyrite);
    let mut piles = vec![];
    for (&pos, &state) in &world.blocks {
        if state.block() == palette.rubble || state.block() == palette.pyrite {
            let [x, y, z] = pos;
            assert_ne!(world.at([x, y - 1, z]).block(), world.key("minecraft:air"));
            piles.push(pos);
        }
    }
    world.blocks.clear();
    for pos in &piles {
        world.set(*pos, "minecraft:oak_planks");
    }
    piece.post_process(&mut world).unwrap();
    for pos in piles {
        assert_eq!(world.at(pos).block(), world.key("minecraft:oak_planks"));
    }
}

#[test]
fn outer_patches_avoid_flint_gravel_and_only_flint_or_limestone_host_secondary_pyrite() {
    let (structure, mut world) = fixture();
    for kind in RockKind::ALL {
        let palette = structure.palettes[&kind];
        world.structure_config = Tag::compound([("rock", Tag::String(kind.as_str().into()))]);
        world.blocks.clear();
        world.draws = [3, 3, 1, 1, 12345].into();
        let found = structure.find_generation_point(&mut world).unwrap();
        found.pieces[0].post_process(&mut world).unwrap();

        // Patches replace just the surface. The central mound has a foundation.
        let patches: Vec<_> = world
            .blocks
            .iter()
            .filter(|&(&[x, y, z], _)| y == 68 && !world.blocks.contains_key(&[x, 66, z]))
            .map(|(_, b)| b.block())
            .collect();
        assert!(patches.contains(&palette.apron));
        assert_eq!(patches.contains(&palette.core), kind != RockKind::Flint);
        assert_eq!(
            world.blocks.values().any(|b| b.block() == palette.pyrite),
            matches!(
                kind,
                RockKind::Flint | RockKind::Limestone | RockKind::Pyrite
            )
        );
    }
}

#[test]
fn vertical_clipping_includes_both_limits_without_attempting_writes_in_neighbouring_sections() {
    let (structure, mut world) = fixture();
    let piece = flint(&mut world, &structure);
    piece.post_process(&mut world).unwrap();
    let whole = std::mem::take(&mut world.blocks);
    for y in 66..=72 {
        world.bounds = BoundingBox::new([2, y, 2], [14, y, 14]);
        piece.post_process(&mut world).unwrap();
        assert!(world.outside.is_empty(), "y={y}");
    }
    assert_eq!(world.blocks, whole);
}

#[test]
fn obsidian_is_exposed_more_often_at_the_top_while_other_deposits_concentrate_in_the_center() {
    let (structure, world) = fixture();
    let material_counts = |rock, top, dist_sq| {
        let palette = structure.palettes[&rock];
        let piece = RubbleOutcropPiece {
            rock,
            palette,
            ground_blocks: structure.ground_blocks.clone(),
            origin: [8, 69, 8],
            core_radius: 2,
            apron_radius: 5,
            height: 3,
            salt: 0,
            bbox: make_bbox([8, 69, 8], 5, 3),
        };
        let mut counts = [0; 4];
        for roll in 0..100 {
            let state = piece.pick_outcrop_block(&world, roll << 16, top, dist_sq, 4.0);
            let i = [
                palette.core,
                palette.secondary,
                palette.accent,
                palette.apron,
            ]
            .iter()
            .position(|&b| b == state.block())
            .unwrap();
            counts[i] += 1;
        }
        counts
    };
    assert_eq!(
        material_counts(RockKind::Obsidian, false, 0.),
        [38, 37, 25, 0]
    );
    assert_eq!(
        material_counts(RockKind::Obsidian, true, 0.),
        [55, 20, 25, 0]
    );
    assert_eq!(material_counts(RockKind::Flint, true, 1.8), [65, 7, 20, 8]);
    assert_eq!(material_counts(RockKind::Flint, true, 2.0), [0, 72, 20, 8]);
}

#[test]
fn slope_foundations_and_ledge_piles_fit_in_the_saved_piece_bounds() {
    let (structure, mut world) = fixture();
    let piece = flint(&mut world, &structure);
    let restored = structure.load_piece(&world, &save(piece.as_ref())).unwrap();
    world.heights.extend([((8, 8), 65), ((9, 8), 73)]);
    restored.post_process(&mut world).unwrap();
    assert!(world.blocks.contains_key(&[8, 62, 8]));
    assert_eq!(
        world.at([9, 76, 8]).block(),
        structure.palettes[&RockKind::Flint].rubble
    );
    let bounds = restored.bounding_box();
    let outside: Vec<_> = world
        .blocks
        .keys()
        .filter(|&&pos| !bounds.is_inside(pos))
        .collect();
    assert!(outside.is_empty(), "{bounds:?} excludes {outside:?}");
}
