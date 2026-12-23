//! A half dome cut through its centre by the trunk, shared by block and item.
use mod_api::ModelLoaderQuad;
use std::f32::consts::PI;

pub const LOADER: &str = "civilization:hoof_fungus";
// Hand-shaped from one end of the attachment to the other. Each sample
// controls outward growth and vertical lift in model pixels. Adjacent bands
// inherit the same bends, including the underside of the lip.
const EDGE: [(f32, f32); 17] = [
    (0., -0.18),
    (-0.12, -0.25),
    (-0.35, -0.22),
    (-0.26, 0.02),
    (0.25, 0.16),
    (0.54, 0.08),
    (0.39, -0.16),
    (0.02, -0.26),
    (-0.42, -0.14),
    (-0.28, 0.18),
    (0.12, 0.38),
    (0.2, 0.29),
    (-0.13, 0.12),
    (-0.45, 0.23),
    (-0.28, 0.45),
    (-0.12, 0.48),
    (0., 0.32),
];
const SEGMENTS: usize = EDGE.len() - 1;
type Point = [f32; 3];

// Radius, height in model pixels and texture of the band ending at this ring.
// Roll the outer lip under the cap, then flatten out towards the pore surface.
const PROFILE: &[(f32, f32, &str)] = &[
    (0., 10.85, "cap"),
    (0.25, 10.68, "cap"),
    (0.48, 10.16, "cap"),
    (0.67, 9.40, "cap"),
    (0.71, 9.20, "ring"),
    (0.84, 8.44, "cap"),
    (0.94, 7.59, "cap"),
    (0.99, 6.89, "cap"),
    (1., 6.49, "lip"),
    (0.96, 6.01, "pores"),
    (0.78, 5.65, "pores"),
    (0., 5.20, "pores"),
];

fn arc(radius: f32, height: f32) -> [Point; SEGMENTS + 1] {
    std::array::from_fn(|i| {
        let angle = PI * (i as f32 / SEGMENTS as f32 - 0.5);
        let (s, c) = angle.sin_cos();
        let (growth, lift) = EDGE[i];
        // Offset the crown towards the fuller shoulder. Fade the scalloping
        // towards the centre so both poles remain single shared vertices.
        let outer = radius * radius;
        let x = 8. - 1.15 * (1. - outer) + s * (8. * radius + growth * outer);
        let depth = c.max(0.) * ((9.5 - 0.65 * s) * radius + growth * outer);
        let y = height + lift * outer + 0.18 * radius * (3. * angle + 0.4).sin();
        [x / 16., y / 16., 1. - depth / 16.]
    })
}

pub fn bake(quads: &mut Vec<ModelLoaderQuad>) {
    let mut previous = arc(PROFILE[0].0, PROFILE[0].1);
    for &(radius, height, texture) in &PROFILE[1..] {
        let next = arc(radius, height);
        let mut push = |mut positions: [Point; 4], rear: bool| {
            // At either pole the quad is a triangle. Keep three distinct
            // vertices first so the renderer can calculate a normal.
            if positions[0] == positions[1] {
                positions.rotate_left(1);
            }
            if positions[1] == positions[2] {
                positions.rotate_left(2);
            }
            quads.push(ModelLoaderQuad {
                positions,
                uvs: positions.map(|[x, y, z]| [x, if rear { 1. - y } else { z }]),
                texture: texture.into(),
                cull: None,
                tint_index: -1,
                // Axis-based shading produces abrupt dark patches on curved sides.
                shade: rear || texture == "pores",
            });
        };
        for i in 0..SEGMENTS {
            push([previous[i], previous[i + 1], next[i + 1], next[i]], false);
        }
        push(
            [previous[0], next[0], next[SEGMENTS], previous[SEGMENTS]],
            true,
        );
        previous = next;
    }
}

#[test]
fn cap_is_closed_and_inside_block() {
    // Every non-degenerate edge must have a matching opposite on its neighbour.
    let mut quads = Vec::new();
    bake(&mut quads);
    assert!(!quads.is_empty());
    let mut edges = std::collections::HashSet::new();
    for q in quads {
        for p in q.positions {
            assert!(p.iter().all(|v| (0.0..=1.0).contains(v)));
        }
        let vertices = q.positions.map(|p| p.map(f32::to_bits));
        for i in 0..4 {
            let (a, b) = (vertices[i], vertices[(i + 1) % 4]);
            if a != b && !edges.remove(&(b, a)) {
                assert!(edges.insert((a, b)));
            }
        }
    }
    assert!(edges.is_empty());
}
