use super::*;
use crate::paleo;

pub(super) fn basket(t: &mut Arena<'_>) -> Check {
    let at = [3, 1, 3];
    t.set([3, 0, 3], "minecraft:stone")?;
    let mut needle = t.stack("civilization:bone_needle", 1)?;
    needle.set_damage(7);
    let mut saved = needle.to_saved_nbt(t.host).ok_or("cannot save needle")?;
    saved.insert("Slot".into(), Tag::Byte(7));
    let mut packed = t.stack(paleo::BASKET, 1)?;
    paleo::patch(
        &mut packed,
        [(
            "civilization:contents",
            Tag::List(vec![Tag::Compound(saved)]),
        )],
    )
    .ok_or("cannot pack basket")?;

    // Dispatch the block's placement hook with the saved item, without a player.
    t.set(at, paleo::BASKET)?;
    let pos = t.pos(at);
    equal(
        t.level.set_placed_by(t.host, pos, Some(&packed)),
        Ok(true),
        "basket placement",
    )?;
    let basket = t
        .host
        .block_entity(t.level, pos)
        .ok_or("missing basket entity")?;
    equal(
        basket.item_slot(t.host, 7),
        Ok(Some(needle)),
        "restored needle",
    )?;
    equal(basket.item_slot(t.host, 0), Ok(None), "sparse slot")?;

    // A hopper consults can_place_item. Direct slot writes bypass that policy.
    let items = t
        .level
        .capability(t.host, &ITEMS, pos, Some(Direction::Up))
        .ok_or("missing basket input")?;
    equal(items.size(t.host), 8, "basket slots from above")?;
    let nested = ItemResource::of(&packed);
    let nuts = t.stack("civilization:hazelnut", 3)?;
    let food = ItemResource::of(&nuts);
    t.host.transaction(|h, tx| {
        equal(
            items.insert(h, tx, 0, &nested, 1),
            0,
            "nested baskets inserted",
        )
    })?;
    let aborted: Result<(), u32> = t
        .host
        .transaction(|h, tx| Err(items.insert(h, tx, 0, &food, 3)));
    equal(aborted, Err(3), "food staged before abort")?;
    equal(basket.item_slot(t.host, 0), Ok(None), "aborted insertion")?;
    t.host
        .transaction(|h, tx| equal(items.insert(h, tx, 0, &food, 3), 3, "food accepted"))?;
    equal(
        basket.item_slot(t.host, 0),
        Ok(Some(nuts)),
        "committed food",
    )?;

    // Suppress the normal spill and verify that a new basket at the same
    // coordinates cannot be accessed through the old handle.
    let air = t
        .host
        .block_state_id("minecraft:air")
        .ok_or("missing air")?;
    let flags = BlockUpdateFlags::CLIENTS
        | BlockUpdateFlags::NEIGHBORS
        | BlockUpdateFlags::SKIP_BLOCK_ENTITY_SIDE_EFFECTS;
    equal(
        t.level.set_block(t.host, pos, air, flags),
        Ok(true),
        "basket removal",
    )?;
    t.set(at, paleo::BASKET)?;
    equal(
        basket.item_slot(t.host, 7),
        Err(BlockEntityItemError::Stale),
        "removed basket handle",
    )?;
    let fresh = t
        .host
        .block_entity(t.level, pos)
        .ok_or("missing replacement basket")?;
    equal(fresh.item_slot(t.host, 7), Ok(None), "replacement basket")
}

pub(super) fn wildlife(t: &mut Arena<'_>) -> Check {
    t.set([3, 0, 3], "minecraft:stone")?;
    let [x, y, z] = t.pos([3, 1, 3]).map(f64::from);
    let pos = [x + 0.5, y, z + 0.5];
    let level = t.level;
    if let Some(cow) = level.spawn_mob(t.host, "minecraft:cow", pos, SpawnReason::Natural) {
        cow.discard(t.host);
        return Err("natural cow spawn escaped suppression".into());
    }
    let cow = level
        .spawn_mob(t.host, "minecraft:cow", pos, SpawnReason::Command)
        .ok_or("command cow spawn was blocked")?;
    equal(cow.discard(t.host), true, "command cow cleanup")?;

    // A spawn in a transaction would defer entity_join_level until commit.
    let bear = level
        .spawn_mob(t.host, "civilization:brown_bear", pos, SpawnReason::Natural)
        .ok_or("natural bear spawn was blocked")?;
    let result = bear_health(t.host, bear);
    let removed = bear.discard(t.host);
    result?;
    equal(removed, true, "bear cleanup")
}

fn bear_health(h: &dyn Host, bear: EntityRef) -> Check {
    let living = h.living(bear).ok_or("missing living bear")?;
    equal(living.max_health(h), Some(64.), "bear health cap")?;
    equal(living.health(h), Some(64.), "bear spawned at full health")
}

pub(super) fn carcass(t: &mut Arena<'_>) -> Check {
    use crate::wildlife::hunt::carcass;
    t.set([3, 0, 3], "minecraft:stone")?;
    let [x, y, z] = t.pos([3, 1, 3]).map(f64::from);
    let rabbit = t
        .level
        .spawn_mob(
            t.host,
            "minecraft:rabbit",
            [x + 0.5, y, z + 0.5],
            SpawnReason::Command,
        )
        .ok_or("rabbit failed to spawn")?;
    // Actual damage-to-loot dispatch spans server ticks and is exercised
    // by the client reload scenario. Here we can race two scavengers on
    // the same real attachment before another entity gets a turn.
    let body = carcass::spawn(t.host, rabbit, "minecraft:rabbit", &[])
        .ok_or("cannot create rabbit carcass")?;
    rabbit.discard(t.host);
    let mob = t.host.mob(body).ok_or("missing carcass mob")?;
    equal(mob.no_ai(t.host), Some(true), "no carcass AI")?;
    equal(
        mob.persistence_required(t.host),
        Some(true),
        "carcass persistence",
    )?;
    equal(carcass::has_meat(t.host, body), true, "meat available")?;
    equal(carcass::scavenge(t.host, body), Some(()), "first scavenger")?;
    equal(carcass::scavenge(t.host, body), None, "second scavenger")?;
    equal(carcass::has_meat(t.host, body), false, "meat consumed")?;
    equal(body.is_alive(t.host), Some(true), "hide and bone remain")
}
