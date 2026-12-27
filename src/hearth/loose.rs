//! The count is the entire state. No fuel, tinder or bundle data.
use super::*;

pub(super) const ID: &str = "civilization:loose_firewood";
pub(super) const MAX: u8 = 4;
pub(super) const PITCH: f32 = 3.6;

pub(super) fn blocks(e: &mut BlocksEvent) {
    let mut b = Block::new(ID, "minecraft:moss_carpet").with_item(false);
    b.properties = BlockProperties {
        hardness: Some(0.2),
        occludes: Some(false),
        replaceable: Some(false),
        push_reaction: Some(PushReaction::Popped),
        ..Default::default()
    };
    b.state_properties.insert(
        "count".into(),
        BlockStateProperty::Enum {
            values: (1..=MAX).map(|n| n.to_string()).collect(),
        },
    );
    b.default_state.insert("count".into(), "1".into());
    let shapes = BlockShapes {
        properties: vec!["count".into()],
        values: (1..=MAX)
            .map(|n| {
                let half = f64::from(n) * f64::from(PITCH) / 32.;
                (
                    n.to_string(),
                    vec![[0.04, 0., 0.5 - half, 0.96, 3. / 16., 0.5 + half]],
                )
            })
            .collect(),
        default: None,
    };
    b.shapes = Some(shapes.clone());
    b.collision_shapes = Some(shapes);
    e.blocks.push(b);
}

pub(super) fn set(h: &mut dyn ServerHost, l: LevelRef, pos: [i32; 3], count: u8) -> Option<bool> {
    if count == 0 {
        return Some(l.remove_block(h, pos, false));
    }
    let state = h.block_state_id(&format!("{ID}[count={count}]"))?;
    Some(l.set_block(h, pos, state, BlockUpdateFlags::CLIENTS) == Ok(true))
}

pub(super) fn cut(n: u8, tool: &str) -> Option<u8> {
    if tool.ends_with("_axe") {
        Some(n.min(MAX))
    } else if crate::tools::FLAKE_IDS.contains(&tool) {
        Some(1)
    } else {
        None
    }
}

#[test]
fn one_stick_per_branch() {
    for n in 1..=MAX {
        assert_eq!(cut(n, "civilization:flint_crude_axe"), Some(n));
        assert_eq!(cut(n, "civilization:flint_flake"), Some(1));
        for other in ["civilization:flint_knife", NEST, BUNDLE, PUNK, bow::BOW] {
            assert_eq!(cut(n, other), None);
        }
    }
}
