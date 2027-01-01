use super::*;

const BASE: [i32; 3] = [3, 0, 3];
const PIT: [i32; 3] = [3, 1, 3];
const HEARTH: &str = "civilization:hearth";

// Each scoped click starts with just the supplied stack. A refund may land
// in the hand it emptied or another slot, so account for both exactly once.
fn inventory(
    t: &Arena<'_>,
    action: &ScopedActionResult,
    expected: &[(&str, u32)],
    step: &str,
) -> Check {
    equal(action.outcome, ActionOutcome::Consumed, step)?;
    let mut actual: Vec<_> = action
        .held
        .iter()
        .chain(&action.other)
        .map(|s| (s.item().id(t.host), s.count()))
        .collect();
    let mut want: Vec<_> = expected.iter().map(|&(id, n)| (id.to_owned(), n)).collect();
    actual.sort_unstable();
    want.sort_unstable();
    equal(actual, want, step)
}

fn property(t: &Arena<'_>, name: &str, expected: &str) -> Check {
    let state = t
        .level
        .block_state(t.host, t.pos(PIT))
        .ok_or("missing hearth state")?;
    let metadata = t.host.block_states();
    let value = state
        .property(&metadata, name)
        .map_err(|e| format!("hearth {name}: {e:?}"))?;
    equal(value, Some(expected), name)
}

fn place(t: &mut Arena<'_>, item: ItemStack) -> Check {
    t.set(BASE, "minecraft:stone")?;
    let placed = t.use_on(BASE, Some(item), false)?;
    inventory(t, &placed, &[], "placing the hearth or bundle")?;
    equal(t.block(PIT)?, HEARTH.to_owned(), "placed block")
}

pub(super) fn wood(t: &mut Arena<'_>) -> Check {
    const WOOD: &str = "civilization:firewood";
    const BUNDLE: &str = "civilization:firewood_bundle";
    const CORD: &str = "civilization:fiber_cord";

    let bundle = t.stack(BUNDLE, 1)?;
    place(t, bundle)?;
    property(t, "stage", "stack_1")?;
    let partial = t.use_on(PIT, Some(t.stack(WOOD, 7)?), false)?;
    inventory(t, &partial, &[(WOOD, 7)], "rejecting a partial stack")?;
    for groups in 2..=4 {
        let add = t.use_on(PIT, Some(t.stack(WOOD, 8)?), false)?;
        inventory(t, &add, &[], "adding a full stack")?;
        property(t, "stage", &format!("stack_{groups}"))?;
    }
    let full = t.use_on(PIT, Some(t.stack(WOOD, 8)?), false)?;
    inventory(t, &full, &[(WOOD, 8)], "rejecting a fifth stack")?;
    let first = t.use_on(PIT, None, false)?;
    inventory(t, &first, &[(WOOD, 8)], "taking one stack without the cord")?;

    // Re-place the actual returned stack so the second pile can only have
    // the three groups that survived the trip through the player's hand.
    let pickup = t.use_on(PIT, None, true)?;
    inventory(
        t,
        &pickup,
        &[(BUNDLE, 1)],
        "picking up the remaining bundle",
    )?;
    equal(t.block(PIT)?, "minecraft:air".to_owned(), "picked-up pile")?;
    let bundle = pickup
        .held
        .or_else(|| pickup.other.into_iter().next())
        .ok_or("missing bundle")?;
    place(t, bundle)?;
    for groups in (1..=3).rev() {
        property(t, "stage", &format!("stack_{groups}"))?;
        let take = t.use_on(PIT, None, false)?;
        if groups == 1 {
            inventory(
                t,
                &take,
                &[(WOOD, 8), (CORD, 1)],
                "last stack returns the cord",
            )?;
        } else {
            inventory(t, &take, &[(WOOD, 8)], "taking wood from the restored pile")?;
        }
    }
    equal(t.block(PIT)?, "minecraft:air".to_owned(), "empty pile")
}

pub(super) fn kitchen(t: &mut Arena<'_>) -> Check {
    const SPIT: &str = "civilization:roasting_spit";
    const PORK: &str = "minecraft:porkchop";
    const CORNER: [f64; 3] = [0.16, 0.7, 0.16];

    // The test rotates its hit point, while the rack bits are world-facing.
    let rack = ["1", "2", "8", "4"][usize::from(t.context.rotation % 4)];
    let hearth = t.stack(HEARTH, 1)?;
    place(t, hearth)?;
    let install = t.use_at(PIT, CORNER, Some(t.stack(SPIT, 1)?), false)?;
    inventory(t, &install, &[], "installing a spit before ignition")?;
    property(t, "rack", rack)?;
    let cold = t.use_at(PIT, CORNER, Some(t.stack(PORK, 2)?), false)?;
    inventory(t, &cold, &[(PORK, 2)], "unlit hearth rejects pork")?;

    let now = t.level.game_time(t.host).ok_or("missing level time")?;
    let punk = t.stack(crate::tinder::PUNK, 1)?;
    let (ember, _) = crate::hearth::ember::kindle(&punk, now, crate::tinder::PUNK)
        .ok_or("could not prepare a live ember")?;
    let lit = t.use_on(PIT, Some(ember), false)?;
    inventory(t, &lit, &[], "lighting the hearth from an ember")?;
    property(t, "stage", "small")?;

    let cook = t.use_at(PIT, CORNER, Some(t.stack(PORK, 2)?), false)?;
    inventory(t, &cook, &[(PORK, 1)], "putting one portion on the spit")?;
    let raw = t.use_at(PIT, CORNER, None, true)?;
    inventory(t, &raw, &[(PORK, 1)], "taking back the raw portion")?;
    property(t, "rack", rack)?;
    let tool = t.use_at(PIT, CORNER, None, true)?;
    inventory(t, &tool, &[(SPIT, 1)], "removing the empty spit")?;
    property(t, "rack", "0")?;
    let bare = t.use_at(PIT, CORNER, Some(t.stack(PORK, 1)?), false)?;
    inventory(t, &bare, &[(PORK, 1)], "pork requires equipment")
}
