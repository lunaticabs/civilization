use super::*;
use mod_api::testing::FakeHost;

const POS: [i32; 3] = [3, 64, -7];

fn setup() -> (FakeHost, [ItemKey; 2]) {
    let (mut h, [_, food, tool]) =
        crate::test_items([ID, "civilization:hazelnut", "civilization:bone_needle"]);
    h.level.block_entity(POS).with_items(SLOTS);
    h.join(1, 1);
    (h, [food, tool])
}

fn contents(h: &FakeHost) -> &[Option<ItemStack>] {
    &h.level
        .block_entity_at(POS)
        .unwrap()
        .items
        .as_ref()
        .unwrap()
        .slots
}

fn write(h: &mut FakeHost, tx: &Transaction, slot: u32, stack: &ItemStack) -> Result<(), ()> {
    assert!(h.journal.holds(tx));
    h.level.block_entity(POS).items.as_mut().unwrap().slots[slot as usize] = Some(stack.clone());
    Ok(())
}

fn give(h: &mut FakeHost, tx: &Transaction, stack: ItemStack) -> Result<(), ()> {
    let dest = ItemPlace::PlayerSlot { player: 1, slot: 0 };
    let moved = dest.insert(h, tx, &ItemResource::of(&stack), stack.count());
    (moved == stack.count()).then_some(()).ok_or(())
}

#[test]
fn legacy_placement_requires_every_stack_to_decode_before_consuming_the_basket() {
    let (h, [basket, food, tool]) =
        crate::test_items([ID, "civilization:hazelnut", "civilization:bone_needle"]);
    let nuts = ItemStack::new(food, 3).unwrap();
    let needle = ItemStack::of(tool);
    let legacy = |key, last| {
        let contents = vec![
            Tag::Compound(nuts.to_saved_nbt(&h).unwrap()),
            Tag::Compound(last),
        ];
        let mut stack = ItemStack::of(key);
        patch(&mut stack, [(kit::STORED, Tag::List(contents))]).unwrap();
        stack
    };
    let valid = legacy(basket, needle.to_saved_nbt(&h).unwrap());
    assert!(!unreadable_basket(&h, &valid));
    assert_eq!(
        saved_items(&h, &valid).unwrap(),
        [(0, nuts.clone()), (1, needle)]
    );
    assert!(unreadable_basket(&h, &legacy(basket, Compound::default())));
    assert!(!unreadable_basket(&h, &legacy(tool, Compound::default())));
}

#[test]
fn basket_slots_reject_nesting_by_click_and_automation_but_allow_return_to_inventory() {
    let block = crate::test_world::register(|r| r.block_key(ID));
    let (h, [basket, food]) = crate::test_items([ID, "civilization:hazelnut"]);
    let part = Basket(basket);
    for (item, allowed) in [(basket, false), (food, true)] {
        let stack = &ItemStack::of(item);
        let mut menu = MenuSlotRulesEvent {
            menu: ID,
            slot: 0,
            container: MenuContainer::Main,
            stack,
            context: &MenuSlotContext::default(),
            may_place: true,
            max_stack: 1,
        };
        part.menu_slot_rules(&h, &mut menu);
        assert_eq!(menu.may_place, allowed);
        menu.container = MenuContainer::Player;
        menu.may_place = true;
        part.menu_slot_rules(&h, &mut menu);
        assert!(menu.may_place);
        let mut automation = CanPlaceItemEvent {
            pos: BlockPos::new(0, 0, 0),
            state: BlockStateRecord::new(block, 0).into(),
            entity: &ModBlockEntity::default(),
            slot: 0,
            stack,
        };
        assert_eq!(part.can_place_item(&mut automation), Some(allowed));
    }
}

#[test]
fn failed_removal_cancels_the_pickup_even_when_it_would_overflow() {
    let (mut h, [food, tool]) = setup();
    h.level.block_entity(POS).items.as_mut().unwrap().slots[6] = ItemStack::new(food, 5);
    let original = contents(&h).to_vec();
    let packed = pack(&h, |i| Some(original[i as usize].clone())).unwrap();
    for full in [false, true] {
        if full {
            h.players
                .get_mut(1)
                .unwrap()
                .slots
                .insert(0, ItemStack::of(tool));
        }
        let before = h.players.get(1).unwrap().slots.clone();
        let ok = pick_up(&mut h, packed.clone(), false, give, |h| {
            let player = h.players.get(1).unwrap();
            if full {
                assert_eq!(player.given, std::slice::from_ref(&packed));
            } else {
                assert_eq!(player.slots[&0], packed);
            }
            h.level.remove_block_entity(POS).unwrap();
            false
        });
        assert!(!ok);
        assert_eq!(contents(&h), original);
        assert_eq!(h.players.get(1).unwrap().slots, before);
        assert!(h.players.get(1).unwrap().given.is_empty());
        assert_eq!(h.journal.depth(), 0);
    }
}

#[test]
fn a_refused_pickup_leaves_the_basket_in_place_for_retry() {
    let (mut h, [food, _]) = setup();
    h.level.block_entity(POS).items.as_mut().unwrap().slots[3] = ItemStack::new(food, 5);
    let packed = pack(&h, |i| Some(contents(&h)[i as usize].clone())).unwrap();
    let remove = |h: &mut FakeHost| h.level.remove_block_entity(POS).is_some();
    assert!(!pick_up(
        &mut h,
        packed.clone(),
        true,
        |_, _, _| Err(()),
        remove
    ));
    assert_eq!(contents(&h)[3], ItemStack::new(food, 5));
    assert!(pick_up(&mut h, packed.clone(), true, give, remove));
    assert!(h.level.block_entity_at(POS).is_none());
    assert_eq!(h.players.get(1).unwrap().slots[&0], packed);
    assert!(h.players.get(1).unwrap().given.is_empty());
}

#[test]
fn any_failed_restore_returns_every_stack_once_after_rollback() {
    let (mut h, [food, tool]) = setup();
    let items = vec![
        (0, ItemStack::of(tool)),
        (3, ItemStack::new(food, 7).unwrap()),
        (7, ItemStack::of(food)),
    ];
    for &(fail, _) in &items {
        let mut drops = vec![];
        restore(
            &mut h,
            items.clone(),
            |h, tx, slot, stack| {
                if slot == fail {
                    return Err(());
                }
                write(h, tx, slot, stack)
            },
            |h, stack| {
                assert_eq!(h.journal.depth(), 0);
                assert!(contents(h).iter().all(Option::is_none));
                drops.push(stack);
            },
        );
        assert_eq!(
            drops,
            items.iter().map(|(_, s)| s.clone()).collect::<Vec<_>>(),
            "slot {fail}"
        );
    }
}

#[test]
fn every_basket_slot_pattern_survives_packing_saving_and_placement() {
    let (mut h, [food, tool]) = setup();
    for mask in 0..1u16 << SLOTS {
        let mut original = vec![None; SLOTS];
        for (i, cell) in original.iter_mut().enumerate() {
            if mask & (1 << i) == 0 {
                continue;
            }
            let mut item = if i % 2 == 0 {
                ItemStack::new(food, i as u32 + 1).unwrap()
            } else {
                let mut needle = ItemStack::of(tool);
                needle.set_damage(i as u32);
                needle
            };
            patch(&mut item, [("test:origin", Tag::Int(i as i32))]).unwrap();
            *cell = Some(item);
        }
        let packed = pack(&h, |i| Some(original[i as usize].clone())).unwrap();
        let saved = packed.to_saved_nbt(&h).unwrap();
        let loaded = ItemStack::from_saved_nbt(&h, &saved).unwrap();
        assert_eq!(loaded, packed, "mask {mask:08b}");
        let items = saved_items(&h, &loaded).unwrap();
        h.level.block_entity(POS).with_items(SLOTS);
        restore(&mut h, items, write, |_, _| {
            panic!("unexpected spill, mask {mask:08b}")
        });
        assert_eq!(contents(&h), original, "mask {mask:08b}");
    }
}
