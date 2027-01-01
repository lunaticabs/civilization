use super::*;
use crate::forage;
use std::collections::BTreeMap;

// Count items, not entities. Merging two identical drops must not hide a second harvest.
fn loot(t: &mut Arena<'_>, expected: &[&str], what: &str) -> Check {
    let mut counts = BTreeMap::<String, u32>::new();
    for stack in t.drops()? {
        *counts.entry(stack.item().id(t.host)).or_default() += stack.count();
    }
    let wanted = expected.iter().map(|&id| (id.to_owned(), 1)).collect();
    equal(counts, wanted, what)
}

pub(super) fn cattail(t: &mut Arena<'_>) -> Check {
    let root = [3, 1, 3];
    let top = [3, 4, 3];
    t.set([3, 0, 3], "minecraft:stone")?;
    t.set(
        root,
        "civilization:cattail_stem[stage=root,waterlogged=true]",
    )?;
    t.set(
        [3, 2, 3],
        "civilization:cattail_stem[stage=stem,waterlogged=true]",
    )?;
    t.set([3, 3, 3], "civilization:cattail[stage=base]")?;
    t.set(top, "civilization:cattail[stage=picked]")?;

    // A player who took the seed head cannot also claim the rhizome.
    let stick = t.stack(forage::STICK, 1)?;
    t.break_block(root, Some(stick.clone()))?;
    equal(
        t.block(root)?,
        "civilization:cattail_stem".to_owned(),
        "spent root",
    )?;
    equal(
        t.block(top)?,
        "civilization:cattail".to_owned(),
        "picked crown",
    )?;
    loot(t, &[], "picked cattail drops")?;

    t.set(top, "civilization:cattail[stage=ripe]")?;
    t.break_block(root, Some(stick))?;
    for (y, block) in [
        (1, "minecraft:water"),
        (2, "minecraft:water"),
        (3, "minecraft:air"),
        (4, "minecraft:air"),
    ] {
        equal(
            t.block([3, y, 3])?,
            block.to_owned(),
            &format!("cattail layer {y}"),
        )?;
    }
    loot(
        t,
        &["civilization:cattail_rhizome"],
        "root harvest without a second seed head",
    )
}

pub(super) fn tools(t: &mut Arena<'_>) -> Check {
    const LOG: &str = "minecraft:oak_log";
    const YAM: &str = "civilization:wild_yam_plant";
    let at = [3, 1, 3];
    t.set([3, 0, 3], "minecraft:stone")?;
    // A lone log avoids the standing-tree felling path. Both blocks can
    // actually be broken bare-handed, but neither should pay out that way.
    let mut expected = Vec::new();
    for (block, tool, drop) in [
        (LOG, None, None),
        (YAM, None, None),
        (LOG, Some("minecraft:iron_axe"), Some(LOG)),
        (YAM, Some(forage::HARD), Some("civilization:wild_yam")),
    ] {
        t.set(at, block)?;
        equal(t.block(at)?, block.to_owned(), "harvest target")?;
        let held = tool.map(|id| t.stack(id, 1)).transpose()?;
        t.break_block(at, held)?;
        equal(
            t.block(at)?,
            "minecraft:air".to_owned(),
            &format!("breaking {block} with {tool:?}"),
        )?;
        expected.extend(drop);
        loot(t, &expected, &format!("{block} drops after using {tool:?}"))?;
    }
    Ok(())
}

// Query the same two shapes the game uses for the crosshair and movement.
// The basket handle is selectable, but only the lower half blocks movement.
pub(super) fn collision(t: &mut Arena<'_>) -> Check {
    let relative = [3, 1, 3];
    let at = t.pos(relative);
    let [x, y, z] = at.map(f64::from);
    t.set([3, 0, 3], "minecraft:stone")?;
    for (id, stop, solid) in [
        ("civilization:snare", 0.05, false),
        (crate::paleo::BASKET, 0.6, false),
        (crate::paleo::BASKET, 0.4, true),
    ] {
        if t.block(relative)? != id {
            t.set(relative, id)?;
        }
        for (mode, expected) in [(ClipBlock::Outline, true), (ClipBlock::Collider, solid)] {
            let hit = t
                .level
                .clip(
                    t.host,
                    [x + 0.5, y + 1.5, z + 0.5],
                    [x + 0.5, y + stop, z + 0.5],
                    mode,
                    ClipFluid::None,
                )
                .ok_or("level refused raycast")?;
            equal(
                (!hit.miss).then_some(hit.block),
                expected.then_some(at),
                &format!("{id} {mode:?} down to {stop}"),
            )?;
        }
    }
    Ok(())
}
