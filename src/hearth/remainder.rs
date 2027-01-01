//! On keyboard close, drop the outstanding result and leave the freed cord
//! for vanilla to return. Moving the bundle cancels the drop.
use super::{KEYS, Keys, bundling::STACK};
use mod_api::*;
use std::cell::Cell;

thread_local! {
    static CLOSING: Cell<Option<MenuRef>> = const { Cell::new(None) };
}

pub fn reset() {
    CLOSING.set(None);
}

fn outstanding(h: &dyn ClientHost, menu: MenuRef) -> Option<ItemKey> {
    let k = KEYS.get()?;
    let kind = menu.inventory_type(h);
    last_bundle(k, kind.as_deref(), |i| menu.slot(h, i).flatten()).then_some(k.wood)
}

fn last_bundle(k: &Keys, kind: Option<&str>, slot: impl Fn(usize) -> Option<ItemStack>) -> bool {
    let end = match kind {
        Some("inventory") => 4,
        Some("minecraft:crafting") => 9,
        _ => return false,
    };
    slot(0).is_some_and(|s| s.item() == k.wood && s.count() == STACK)
        && (1..=end).any(|i| {
            slot(i).is_some_and(|s| s.item() == k.bundle && super::bundling::groups(&s) == 1)
        })
}

pub fn close_key(h: &dyn ClientHost, key: &str) -> bool {
    let Some(menu) = h.screen_menu() else {
        return false;
    };
    if outstanding(h, menu).is_none()
        || !(key == "key.keyboard.escape"
            || h.all_keybinds()
                .iter()
                .any(|k| k.id == "key.inventory" && k.key == key))
    {
        return false;
    }
    CLOSING.set(Some(menu));
    true
}

pub fn frame(h: &mut dyn ClientHost) {
    let Some(menu) = CLOSING.take() else { return };
    if Some(menu) != h.screen_menu() {
        return;
    }
    if let Some(wood) = outstanding(h, menu) {
        let clicks = close_clicks(wood, menu.carried(h), |i| menu.slot(h, i) == Some(None));
        if !clicks.is_empty() {
            menu.click(h, &clicks);
        }
    }
    menu.close(h);
}

fn close_clicks(
    wood: ItemKey,
    carried: Option<Option<ItemStack>>,
    free: impl Fn(usize) -> bool,
) -> Vec<MenuClick> {
    let drop = MenuClick::Throw {
        slot: 0,
        whole_stack: true,
    };
    let pickup = |slot| MenuClick::Pickup {
        slot,
        button: MouseButton::Left,
    };
    if carried == Some(None) {
        vec![drop]
    } else if let Some(slot) = (10..45).find(|&i| free(i)) {
        // Parking in the crafting grid would invalidate the result.
        let park = pickup(Some(slot));
        vec![park.clone(), drop, park]
    } else if carried
        .flatten()
        .is_some_and(|s| s.item() == wood && s.count() == STACK)
    {
        // With no parking space, the two full stacks are interchangeable.
        vec![pickup(None), pickup(Some(0))]
    } else {
        vec![]
    }
}

#[test]
fn closing_can_only_release_the_last_cord_while_the_bundle_is_still_in_the_grid() {
    let k = crate::test_world::register(super::resolve_keys);
    let bundle = |n| super::bundling::bundle(k.bundle, n);
    for (kind, end) in [("inventory", 4), ("minecraft:crafting", 9)] {
        let pending = |pos, input: Option<ItemStack>, result, n| {
            last_bundle(&k, Some(kind), |i| {
                if i == 0 {
                    ItemStack::new(result, n)
                } else if i == pos {
                    input.clone()
                } else {
                    None
                }
            })
        };
        assert!(pending(1, bundle(1), k.wood, 8));
        assert!(pending(end, bundle(1), k.wood, 8));
        assert!(!pending(end + 1, bundle(1), k.wood, 8));
        assert!(!pending(end, bundle(2), k.wood, 8));
        assert!(!pending(end, Some(ItemStack::of(k.cord)), k.wood, 8));
        assert!(!pending(end, bundle(1), k.wood, 7));
        assert!(!pending(end, bundle(1), k.cord, 8));
    }
    assert!(!last_bundle(&k, Some("chest"), |_| unreachable!()));
}

#[test]
fn a_close_drops_the_result_without_losing_an_unrelated_cursor_stack() {
    let k = crate::test_world::register(super::resolve_keys);
    let drop = MenuClick::Throw {
        slot: 0,
        whole_stack: true,
    };
    let pickup = |slot| MenuClick::Pickup {
        slot,
        button: MouseButton::Left,
    };
    let clicks = |held, empty| close_clicks(k.wood, Some(held), |i| i == empty);
    assert_eq!(clicks(None, 10), std::slice::from_ref(&drop));
    assert_eq!(
        clicks(Some(ItemStack::of(k.cord)), 44),
        [pickup(Some(44)), drop, pickup(Some(44))]
    );
    // A free crafting slot cannot be used to park the cursor.
    assert!(clicks(ItemStack::new(k.cord, 8), 3).is_empty());
    assert!(clicks(ItemStack::new(k.wood, 7), 3).is_empty());
    assert_eq!(
        clicks(ItemStack::new(k.wood, 8), 3),
        [pickup(None), pickup(Some(0))]
    );
}
