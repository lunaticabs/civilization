use super::*;
use Task::*;

#[test]
fn approach_keeps_direction_and_stops_in_reach() {
    let from = [3.5, 64., 4.5];
    for (task, pos, radius) in [(Drill, [0, 64, 0], 1.), (Chop, [0, 65, 0], 1.6)] {
        let mut sweeps = 0;
        let end = task
            .destination(from, pos, |a, b| {
                sweeps += 1;
                assert_eq!(b[1], 64.);
                assert!((a[0] - b[0]).hypot(a[2] - b[2]) <= 0.1250001);
                true
            })
            .unwrap();
        // Six blocks of reach minus one block of clearance means at most
        // five blocks of travel, with eight collision sweeps per block.
        assert!(sweeps <= 40, "excessive collision checks: {sweeps}");
        assert!((end[0] - 0.5 - radius * 0.6).abs() < 1e-8);
        assert!((end[2] - 0.5 - radius * 0.8).abs() < 1e-8);
        assert!(task.close(end, pos));
        assert!(!task.close(from, pos));
    }
}

#[test]
fn no_jump_across_a_gap_or_up_to_a_high_target() {
    for task in [Chop, Drill] {
        let from = [0.5, 10., 4.5];
        assert_eq!(
            task.destination(from, [0, 10, 0], |_, b| b[2].floor() != 3.),
            None
        );
        assert_eq!(task.destination(from, [0, 13, 0], |_, _| true), None);
    }
}

#[test]
fn reach_is_measured_to_the_centre_and_includes_the_edge() {
    let pos = [0, 5, 0];
    assert!(Chop.close([0.5, 5., 2.5], pos));
    assert!(!Chop.close([0.5, 5., 2.51], pos));
    assert!(Drill.close([0.5, 5., 1.5], pos));
    assert!(!Drill.close([0.5, 5., 1.51], pos));
    for height in [4.5, 5.5] {
        assert!(Drill.close([0.5, height, 1.5], pos));
    }
    for height in [4.48, 5.52] {
        assert!(!Drill.close([0.5, height, 1.5], pos));
    }
}

fn hit(block: Pos) -> ClipHit {
    ClipHit {
        miss: false,
        block,
        face: BlockFace::Up,
        location: [0.; 3],
        inside: false,
        world_border: false,
    }
}

#[test]
fn the_approach_stops_at_six_blocks_and_must_face_the_target_from_the_new_position() {
    let pos = [0, 64, 2];
    let from = [0.5, 64., -3.5];
    let to = [0.5, 64., 1.5];
    let route = |from, result| {
        Drill.alignment(
            from,
            65.62,
            pos,
            |_, _| true,
            |eyes, aim| {
                assert_eq!(eyes, [0.5, 65.62, 1.5]);
                assert_eq!(aim, [0.5, 64.12, 2.5]);
                result
            },
        )
    };
    let target = hit(pos);
    let (end, [yaw, pitch]) = route(from, Some(target)).unwrap();
    assert_eq!(end, to);
    assert_eq!(yaw, 0.);
    // The target lies 1.5 blocks below the eyes at a horizontal distance of 1.
    assert!((pitch - 56.31).abs() < 0.01);
    assert!(route([0.5, 64., -3.51], Some(target)).is_none());
    for obstruction in [
        None,
        Some(hit([0, 64, 1])),
        Some(ClipHit {
            miss: true,
            ..target
        }),
        Some(ClipHit {
            world_border: true,
            ..target
        }),
    ] {
        assert!(route(from, obstruction).is_none());
    }
}

#[test]
fn diagonal_approaches_use_the_players_eye_height_and_direction() {
    let pos = [0, 65, 2];
    let from = [3.5, 64., 6.5];
    let (_, [yaw, pitch]) = Chop
        .alignment(from, 65.62, pos, |_, _| true, |_, _| Some(hit(pos)))
        .unwrap();
    // A three-by-four diagonal. The chop target sits 0.12 below the eyes
    // at the final distance of 1.6 blocks.
    assert!((yaw - 143.13).abs() < 0.01);
    assert!((pitch - 4.29).abs() < 0.01);
}

const START: Point = [4.5, 65., 7.5];
const END: Point = [4.625, 65., 7.5];
const BORDER: [f64; 4] = [0., 0., 16., 16.];
const FLOOR: [f64; 6] = [0., 64., 0., 16., 65., 16.];

fn overlaps(a: [f64; 6], b: [f64; 6]) -> bool {
    (0..3).all(|axis| a[axis] < b[axis + 3] && a[axis + 3] > b[axis])
}

fn crosses(border: [f64; 4], solids: &[[f64; 6]], entity: Option<Point>) -> bool {
    safe(
        border,
        START,
        END,
        |volume| Some(solids.iter().any(|&solid| overlaps(volume, solid))),
        |lo, hi| {
            Some(entity.is_some_and(|p| (0..3).all(|axis| (lo[axis]..hi[axis]).contains(&p[axis]))))
        },
        |_| Some(("minecraft:air".to_owned(), 0.)),
    )
    .unwrap()
}

#[test]
fn the_whole_step_fits_inside_the_border_including_the_player_shoulders() {
    // At the start the player's west edge touches the border; at the
    // destination the east edge does. Touching is allowed on all four sides.
    let touching = [4.2, 7.2, 4.925, 7.8];
    assert!(crosses(touching, &[FLOOR], None));
    for edge in 0..4 {
        let mut narrower = touching;
        narrower[edge] += if edge < 2 { 0.01 } else { -0.01 };
        assert!(!crosses(narrower, &[FLOOR], None), "edge {edge}");
    }
}

#[test]
fn a_safe_step_needs_space_for_head_and_body_and_clear_ground() {
    assert!(!crosses(BORDER, &[], None));
    assert!(crosses(BORDER, &[FLOOR], None));
    let ceiling = [0., 66.75, 0., 16., 67., 16.];
    assert!(!crosses(BORDER, &[FLOOR, ceiling], None));
    let wall = [4.9, 65., 7., 5., 66., 8.];
    assert!(!crosses(BORDER, &[FLOOR, wall], None));
    assert!(!crosses(BORDER, &[FLOOR], Some([4.3, 66.7, 7.25])));
    assert!(crosses(BORDER, &[FLOOR], Some([4.3, 66.9, 7.25])));
}

#[test]
fn the_footing_probe_catches_a_lip_but_cannot_bridge_a_gap() {
    for axis in [0, 2] {
        for side in [-1., 1.] {
            let mut slab = FLOOR;
            let edge = if side < 0. { axis + 3 } else { axis };
            slab[edge] = END[axis] + side * 0.005;
            assert!(crosses(BORDER, &[slab], None));
            slab[edge] = END[axis] + side * 0.1;
            assert!(!crosses(BORDER, &[slab], None));
        }
    }
}

#[test]
fn the_path_rejects_dangerous_ground_and_liquids_above_the_feet() {
    let passing = |height, id: &str, fluid| {
        safe(
            BORDER,
            START,
            END,
            |volume| Some(overlaps(volume, FLOOR)),
            |_, _| Some(false),
            |[_, y, _]| {
                Some(if y == height {
                    (id.into(), fluid)
                } else {
                    ("minecraft:air".into(), 0.)
                })
            },
        )
        .unwrap()
    };
    assert!(passing(64, "minecraft:water", 1.));
    assert!(!passing(65, "minecraft:water", 0.1));
    assert!(!passing(64, "minecraft:magma_block", 0.));
    assert!(!passing(66, "minecraft:fire", 0.));
    assert!(passing(67, "minecraft:fire", 0.));
    assert!(passing(63, "minecraft:magma_block", 0.));
}
