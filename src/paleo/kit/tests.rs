use super::*;
use mod_api::testing::FakeHost;

#[test]
fn sewing_wears_the_same_needle_once_and_consumes_it_on_the_last_stitch() {
    let (h, [key]) = crate::test_items([NEEDLE]);
    let mut needle = ItemStack::of(key);
    for stitch in 1..=24 {
        let mut next = None;
        Needle.crafting_remainder(
            &h,
            &mut CraftingRemainderEvent {
                stack: &needle,
                remainder: &mut next,
            },
        );
        if stitch == 24 {
            assert!(next.is_none());
            break;
        }
        needle = next.unwrap();
        assert_eq!(needle.item(), key);
        assert_eq!(needle.damage(), stitch);
    }
}

fn use_bag(
    h: &mut FakeHost,
    hand: Hand,
    sneak: bool,
    deliver: impl FnOnce(&mut dyn ServerHost, ItemStack) -> Result<(), ()>,
) -> Option<(usize, usize)> {
    let bag = ItemPlace::PlayerHand { player: 1, hand }.stack(h).unwrap();
    transfer(
        h,
        &UseItemEvent {
            player: 1,
            player_entity_id: 1,
            hand,
            stack: &bag,
        },
        sneak,
        deliver,
    )
}

#[test]
fn a_stale_use_event_cannot_withdraw_a_new_deposit() {
    let (mut h, [pouch, nuts]) = crate::test_items([POUCH, "civilization:hazelnut"]);
    let empty = ItemStack::of(pouch);
    let player = h.join(1, 1);
    player.slots.insert(0, empty.clone());
    player.slots.insert(-106, ItemStack::of(nuts));
    let stale = UseItemEvent {
        player: 1,
        player_entity_id: 1,
        hand: Hand::Main,
        stack: &empty,
    };
    assert_eq!(
        use_bag(&mut h, Hand::Main, false, |_, _| unreachable!()),
        Some((1, 4))
    );
    let before = h.players.get(1).unwrap().slots.clone();

    assert_eq!(
        transfer(&mut h, &stale, true, |_, _| panic!("stale withdrawal")),
        None
    );
    assert_eq!(h.players.get(1).unwrap().slots, before);
    assert_eq!(
        use_bag(&mut h, Hand::Main, true, |_, s| {
            assert_eq!(s, ItemStack::of(nuts));
            Ok(())
        }),
        Some((0, 4))
    );
}

#[test]
fn aborting_a_pouch_deposit_restores_both_hands_and_the_entire_stack() {
    let (mut h, [pouch, nuts]) = crate::test_items([POUCH, "civilization:hazelnut"]);
    for (hand, bag_slot, input_slot) in [(Hand::Main, 0, -106), (Hand::Off, -106, 0)] {
        let player = h.join(1, 1);
        player.slots.insert(bag_slot, ItemStack::of(pouch));
        player
            .slots
            .insert(input_slot, ItemStack::new(nuts, 13).unwrap());
        let before = player.slots.clone();
        let result: Result<(), ()> = h.transaction(|h, _| {
            assert_eq!(use_bag(h, hand, false, |_, _| unreachable!()), Some((1, 4)));
            let held = &h.players.get(1).unwrap().slots;
            assert!(!held.contains_key(&input_slot));
            let stored = contents(&held[&bag_slot]).unwrap();
            assert_eq!(
                stored,
                [Tag::Compound(before[&input_slot].to_saved_nbt(h).unwrap())]
            );
            Err(())
        });
        assert!(result.is_err());
        assert_eq!(h.players.get(1).unwrap().slots, before);
    }
}

#[test]
fn refused_withdrawal_can_be_retried_once_without_losing_spear_wear() {
    let (mut h, [bag, spear, other]) =
        crate::test_items([SPEAR_BAG, "civilization:flint_spear", "minecraft:stick"]);
    let mut spear = ItemStack::of(spear);
    spear.set_damage(17);
    let player = h.join(1, 1);
    player.slots.insert(0, ItemStack::of(bag));
    player.slots.insert(-106, spear.clone());
    assert_eq!(
        use_bag(&mut h, Hand::Main, false, |_, _| unreachable!()),
        Some((1, 6))
    );
    let player = h.players.get_mut(1).unwrap();
    player.slots.insert(-106, ItemStack::of(other));
    let before = player.slots.clone();

    let rejected = use_bag(&mut h, Hand::Main, true, |h, item| {
        assert_eq!(item, spear);
        let live = ItemPlace::PlayerHand {
            player: 1,
            hand: Hand::Main,
        }
        .stack(h)
        .unwrap();
        assert!(contents(&live).unwrap().is_empty());
        Err(())
    });
    assert_eq!(rejected, None);
    assert_eq!(h.players.get(1).unwrap().slots, before);

    let mut received = vec![];
    let mut withdraw = || {
        use_bag(&mut h, Hand::Main, true, |_, item| {
            received.push(item);
            Ok(())
        })
    };
    assert_eq!(withdraw(), Some((0, 6)));
    assert_eq!(withdraw(), None);
    assert_eq!(received, [spear]);
    assert_eq!(h.players.get(1).unwrap().slots[&-106], ItemStack::of(other));
}

mod module_tests {
    use super::*;
    use crate::test_world::{ALICE, TestWorld};

    #[test]
    fn only_a_sneak_heated_stick_burns_and_its_deadline_survives_reload() {
        let mut w = TestWorld::new(1);
        w.join(ALICE);
        w.advance(12700);
        for (input, output) in [
            ("minecraft:stick", "civilization:hardened_handle"),
            ("civilization:raw_hide", "civilization:hide_glue"),
            ("civilization:rawhide_strip", "civilization:hide_glue"),
            ("civilization:bone", "civilization:bone_glue"),
            ("civilization:birch_bark", "civilization:birch_tar"),
        ] {
            assert_eq!(heat(input, false), Some(output));
            let item = heated_at(&w.host, output, || None).unwrap();
            assert_eq!(item, ItemStack::of(w.key(output)));
        }
        assert_eq!(heat("minecraft:flint", true), None);
        let product = heat("minecraft:stick", true).unwrap();
        assert_eq!(product, BRAND);
        let brand = heated_at(&w.host, product, || Some(w.now)).unwrap();
        w.put(ALICE, 0, brand);
        w.advance(599);
        w.reload();
        let held = w.slot(ALICE, 0).unwrap();
        assert!(flame_at(&w.host, held, || Some(w.now)));
        assert!(!flame_at(&w.host, held, || Some(w.now + 1)));
    }

    #[test]
    fn a_full_pouch_keeps_the_fifth_stack_and_reopens_in_lifo_order() {
        let mut w = TestWorld::new(17);
        w.join(ALICE);
        w.give(ALICE, 0, POUCH, 1);
        for n in 1..=4 {
            w.give(ALICE, -106, "civilization:hazelnut", n);
            assert_eq!(
                use_bag(&mut w.host, Hand::Main, false, |_, _| unreachable!()),
                Some((n as usize, 4))
            );
        }
        w.give(ALICE, -106, "minecraft:flint", 1);
        let full = w.host.players.get(ALICE).unwrap().slots.clone();
        assert_eq!(
            use_bag(&mut w.host, Hand::Main, false, |_, _| unreachable!()),
            None
        );
        assert_eq!(w.host.players.get(ALICE).unwrap().slots, full);
        w.reload();

        let mut taken = vec![];
        for n in (0..4).rev() {
            assert_eq!(
                use_bag(&mut w.host, Hand::Main, true, |_, s| {
                    taken.push(s.count());
                    Ok(())
                }),
                Some((n, 4))
            );
        }
        assert_eq!(taken, [4, 3, 2, 1]);
        assert_eq!(w.count(ALICE, "minecraft:flint"), 1);
        assert_eq!(
            use_bag(&mut w.host, Hand::Main, true, |_, _| unreachable!()),
            None
        );
    }
}

mod integration_tests {
    use super::*;
    use crate::test_world::{ALICE, TestWorld};

    #[test]
    fn a_recovered_spear_keeps_its_wear_through_bag_storage_reload_and_a_second_throw() {
        let mut w = TestWorld::new(8);
        let spear = "civilization:flint_spear";
        w.join(ALICE);
        w.give(ALICE, 0, spear, 1);
        w.give(ALICE, -106, SPEAR_BAG, 1);
        w.throw_spear(ALICE, 0, 20, 50).unwrap();
        w.spear_hit(50, true).unwrap();
        assert_eq!(w.slot(ALICE, 0).unwrap().damage(), 8);
        assert_eq!(
            use_bag(&mut w.host, Hand::Off, false, |_, _| unreachable!()),
            Some((1, 6))
        );
        w.reload();
        assert_eq!(w.count(ALICE, spear), 0);
        let main = ItemPlace::PlayerHand {
            player: ALICE,
            hand: Hand::Main,
        };
        let retrieved = use_bag(&mut w.host, Hand::Off, true, |host, stack| {
            host.transaction(|host, tx| {
                (main.insert(host, tx, &ItemResource::of(&stack), 1) == 1)
                    .then_some(())
                    .ok_or(())
            })
        });
        assert_eq!(retrieved, Some((0, 6)));
        assert_eq!(w.slot(ALICE, 0).unwrap().damage(), 8);
        assert_eq!(
            use_bag(&mut w.host, Hand::Off, true, |_, _| unreachable!()),
            None
        );
        w.throw_spear(ALICE, 0, 20, 51).unwrap();
        w.spear_hit(51, false).unwrap();
        assert_eq!(w.count(ALICE, spear), 1);
        assert_eq!(w.slot(ALICE, 0).unwrap().damage(), 9);
        assert!(w.practiced(ALICE, "throw"));
    }
}
