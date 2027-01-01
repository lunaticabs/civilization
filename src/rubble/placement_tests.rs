use super::*;
use crate::test_world::{feature::Terrain, register};
use mod_api::{BlockPos, BoundingBox, LevelDimension};

const BASALT: &str = "civilization:basalt_rubble";

fn site() -> (SurfaceRubbleClusterFeature, Terrain) {
    register(|r| {
        (
            SurfaceRubbleClusterFeature::new(r),
            Terrain::new(
                r,
                &[
                    "minecraft:water",
                    "minecraft:oak_planks",
                    "minecraft:red_terracotta",
                    "minecraft:red_glazed_terracotta",
                    BASALT,
                    QUARTZITE,
                ],
            ),
        )
    })
}

#[test]
fn piles_are_selectable_without_blocking_walkers_and_only_valid_counts_can_be_picked_up() {
    let mut blocks = vec![];
    declare_blocks(&mut BlocksEvent {
        blocks: &mut blocks,
    });
    assert_eq!(blocks.len(), 7);
    for b in blocks {
        assert_eq!(b.properties.occludes, Some(false));
        assert_eq!(b.properties.replaceable, Some(false));
        assert_eq!(b.properties.requires_tool, Some(false));
        assert_eq!(b.properties.push_reaction, Some(PushReaction::Popped));
        assert!(b.properties.hardness.is_some_and(|v| v > 0. && v < 1.));
        let visual = b.shapes.unwrap();
        let collision = b.collision_shapes.unwrap();
        for n in 1..=3 {
            let key = n.to_string();
            assert!(collision.values[&key].is_empty());
            assert!(!visual.values[&key].is_empty());
            let state = format!("{}[facing=west,count={n}]", b.id);
            assert_eq!(parse_count_property(&state), Some(n));
        }
    }
    for bad in [
        "missing",
        "pile[count=4]",
        "pile[count=0]",
        "pile[count=1",
        "pile[facing=north]",
    ] {
        assert_eq!(parse_count_property(bad), None);
    }
}

#[test]
fn piles_require_a_sturdy_upper_face_immediately_below() {
    struct Support(bool);
    impl LevelHost for Support {
        fn face_sturdy(
            &self,
            pos: [i32; 3],
            face: BlockFace,
            support: SupportType,
        ) -> Option<bool> {
            assert_eq!(pos, [12, 68, -7]);
            assert_eq!(face, BlockFace::Up);
            assert_eq!(support, SupportType::Full);
            Some(self.0)
        }
    }
    let (_, t) = site();
    let (_, [item]) = crate::test_items([BASALT_CHUNK]);
    let part = RubbleBlockPart { item };
    for solid in [true, false] {
        let mut event = CanSurviveEvent {
            dimension: LevelDimension::Overworld,
            pos: BlockPos::new(12, 69, -7),
            state: t.state(t.key(BASALT)),
        };
        assert_eq!(part.can_survive(&Support(solid), &mut event), Some(solid));
    }
}

#[test]
fn quartzite_requires_water_in_a_cardinal_direction_within_three_blocks_and_two_layers() {
    let (feature, mut t) = site();
    let target = [5, 69, -3];
    for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1], [1, 1]] {
        for d in 1..=4 {
            for depth in 0..=3 {
                t.blocks.clear();
                t.set([5 + dx * d, 69 - depth, -3 + dz * d], "minecraft:water");
                let placed = try_place_rubble(
                    &feature,
                    &mut t,
                    feature.quartzite,
                    [5, -3],
                    &(67..=71),
                    "2",
                    "south",
                );
                let wet = (dx == 0 || dz == 0) && d <= 3 && matches!(depth, 1 | 2);
                assert_eq!(
                    placed,
                    wet.then_some(69),
                    "direction {dx},{dz}, distance {d}, depth {depth}"
                );
                assert_eq!(t.blocks.contains_key(&target), wet);
            }
        }
    }
}

#[test]
fn a_pile_cannot_overwrite_a_build_or_rest_on_unsupported_ground() {
    let (feature, mut t) = site();
    let rock = t.key(BASALT);
    for (ground, free, allowed) in [
        ("minecraft:dirt", true, true),
        ("minecraft:dirt", false, false),
        ("minecraft:air", true, false),
        ("minecraft:oak_planks", true, false),
        ("minecraft:red_terracotta", true, true),
        ("minecraft:red_glazed_terracotta", true, false),
    ] {
        t.blocks.clear();
        t.set([0, 68, 0], ground);
        if !free {
            t.set([0, 69, 0], "minecraft:oak_planks");
        }
        let before = t.blocks.clone();
        let placed = try_place_rubble(&feature, &mut t, rock, [0, 0], &(67..=71), "1", "north");
        assert_eq!(placed.is_some(), allowed, "{ground}, free={free}");
        if !allowed {
            assert_eq!(t.blocks, before);
        }
    }
    for (min, max) in [(69, 80), (60, 68)] {
        t.bounds = BoundingBox::new([-2, min, -2], [2, max, 2]);
        t.blocks.clear();
        assert_eq!(
            try_place_rubble(&feature, &mut t, rock, [0, 0], &(67..=71), "1", "north"),
            None
        );
        assert!(t.blocks.is_empty());
    }
}

fn configure(t: &mut Terrain, count: i64) {
    t.config.values = vec![
        ("block".into(), DatapackValue::Text(BASALT.into())),
        ("min_piles".into(), DatapackValue::Int(count)),
        ("max_piles".into(), DatapackValue::Int(count)),
        ("radius".into(), DatapackValue::Int(4)),
    ];
}

#[test]
fn cluster_follows_the_surface_and_stops_at_its_configured_pile_count() {
    let (feature, mut t) = site();
    configure(&mut t, 5);
    // Radius four: a draw of four is centred. Deliberately retry the centre,
    // reject a three-block drop, then place near, medium and outer piles.
    t.draws.extend([
        0, 1, 1, // centre, three stones facing east
        4, 4, 4, 4, // repeated position
        1, 1, 4, 4, 0, // too far below
        3, 3, 4, 4, 0, 2, // one west
        3, 5, 5, 7, 0, 3, // two south, uneven draws
        4, 4, 6, 4, 1, 0, // one south
        8, 8, 4, 4, 0, // four east
    ]);
    t.heights
        .extend([((7, 10), 66), ((9, 10), 67), ((10, 12), 71)]);
    assert!(feature.place(&mut t, [10, 20, 10]).unwrap());
    assert_eq!(t.blocks.len(), 5);
    for (pos, count, facing) in [
        ([10, 69, 10], "3", "east"),
        ([9, 67, 10], "3", "south"),
        ([10, 71, 12], "2", "west"),
        ([10, 69, 11], "2", "north"),
        ([14, 69, 10], "1", "north"),
    ] {
        let state = t.at(pos);
        assert_eq!(state.block(), t.key(BASALT), "{pos:?}");
        assert_eq!(t.state_property(state, "count"), Some(count));
        assert_eq!(t.state_property(state, "facing"), Some(facing));
    }
}

#[test]
fn invalid_features_and_failed_writes_never_report_success() {
    let (feature, mut t) = site();
    for config in [
        None,
        Some(DatapackValue::Int(1)),
        Some(DatapackValue::Text("other:basalt_rubble".into())),
    ] {
        t.config.values = config
            .into_iter()
            .map(|value| ("block".into(), value))
            .collect();
        assert!(!feature.place(&mut t, [0; 3]).unwrap());
    }
    configure(&mut t, 1);
    for y in [-65, -64, 319, 320] {
        t.surface = y;
        assert!(!feature.place(&mut t, [0; 3]).unwrap());
    }
    t.surface = 69;
    t.reject = Some([0, 69, 0]);
    t.draws.extend([0, 0, 0]);
    t.draws.extend([4, 4, 4, 4, 0, 0].repeat(5));
    assert!(!feature.place(&mut t, [0; 3]).unwrap());
    assert!(t.blocks.is_empty());
}
