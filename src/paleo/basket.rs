//! Placed baskets use the native inventory. Breaking one packs its occupied slots.
use super::*;

pub(crate) const ID: &str = "civilization:gathering_basket";
pub(super) const SLOTS: usize = 8;

// Baskets from before the block inventory had a dense list without slot numbers.
fn slots(tags: &[Tag]) -> Option<Vec<(u32, &Compound)>> {
    if tags.len() > SLOTS {
        return None;
    }
    let mut used = [false; SLOTS];
    let mut result = Vec::with_capacity(tags.len());
    for (index, tag) in tags.iter().enumerate() {
        let Tag::Compound(saved) = tag else {
            return None;
        };
        let slot = match saved.get(&"Slot".into()) {
            Some(Tag::Byte(n)) => usize::try_from(*n).ok()?,
            None => index,
            _ => return None,
        };
        if *used.get(slot)? {
            return None;
        }
        used[slot] = true;
        result.push((slot as u32, saved));
    }
    Some(result)
}

fn saved_items(h: &dyn Host, stack: &ItemStack) -> Option<Vec<(u32, ItemStack)>> {
    slots(&kit::contents(stack)?)?
        .into_iter()
        .map(|(slot, saved)| Some((slot, ItemStack::from_saved_nbt(h, saved)?)))
        .collect()
}

fn unreadable_basket(h: &dyn Host, stack: &ItemStack) -> bool {
    stack.item().id(h) == ID && saved_items(h, stack).is_none()
}

fn pack(h: &dyn Host, read: impl Fn(u32) -> Option<Option<ItemStack>>) -> Option<ItemStack> {
    let mut basket = stack(h, ID, 1)?;
    let mut items = vec![];
    for slot in 0..SLOTS {
        if let Some(item) = read(slot as u32)? {
            let mut saved = item.to_saved_nbt(h)?;
            saved.insert("Slot".into(), Tag::Byte(slot as i8));
            items.push(Tag::Compound(saved));
        }
    }
    if !items.is_empty() {
        patch(&mut basket, [(kit::STORED, Tag::List(items))])?;
    }
    Some(basket)
}

// Staging the pickup first also makes an overflow drop conditional on the
// removal succeeding. Both writes must use the same host transaction.
fn pick_up<H: ServerHost + ?Sized>(
    h: &mut H,
    packed: ItemStack,
    harvest: bool,
    give: impl FnOnce(&mut H, &Transaction, ItemStack) -> Result<(), ()>,
    remove: impl FnOnce(&mut H) -> bool,
) -> bool {
    h.transaction(|h, tx| {
        if harvest || data(&packed).is_some() {
            give(h, tx, packed)?;
        }
        remove(h).then_some(()).ok_or(())
    })
    .is_ok()
}

fn restore<H: ServerHost + ?Sized>(
    h: &mut H,
    items: Vec<(u32, ItemStack)>,
    mut write: impl FnMut(&mut H, &Transaction, u32, &ItemStack) -> Result<(), ()>,
    mut spill: impl FnMut(&mut H, ItemStack),
) {
    let restored = h.transaction(|h, tx| {
        items
            .iter()
            .try_for_each(|(slot, stack)| write(h, tx, *slot, stack))
    });
    // Placement is already committed. Only return the contents once every
    // partial slot write has been rolled back.
    if restored.is_err() {
        for (_, stack) in items {
            spill(h, stack);
        }
    }
}

pub fn basket_click(side: HostSide, e: &mut RightClickBlockEvent) -> Option<Flow> {
    let s = e.click.stack?;
    let h: &dyn Host = match &side {
        HostSide::Client(c) => *c,
        HostSide::Server(server) => *server,
    };
    // Refuse an unreadable old basket on both sides so client prediction
    // doesn't consume the item when the server declines placement.
    if unreadable_basket(h, s) {
        if let HostSide::Server(server) = side
            && let Some(p) = server.player(e.click.player)
        {
            let _ = p.action_bar(server, tr("action.civilization.basket_unreadable"));
        }
        *e.use_item = TriState::False;
        *e.cancellation_result = InteractionResult::Fail;
        return Some(Flow::Cancel);
    }
    let HostSide::Server(h) = side else {
        return None;
    };
    let p = h.player(e.click.player)?;
    // Let normal block use open the menu before a held torch or camp item
    // can claim the click for its custom placement logic.
    let target = p.level(h)?.block_state(h, e.click.pos)?;
    (target.block().id(h) == ID).then_some(Flow::Continue)
}

pub(super) fn blocks(e: &mut BlocksEvent) {
    let mut block = Block::new(ID, "minecraft:oak_planks").with_item(false);
    block.block_item = Some(ID.into());
    block.properties = BlockProperties {
        hardness: Some(0.35),
        requires_tool: Some(false),
        occludes: Some(false),
        push_reaction: Some(PushReaction::Popped),
        ..Default::default()
    };
    let shape = |boxes| BlockShapes {
        properties: vec![],
        values: Default::default(),
        default: Some(boxes),
    };
    let body = [0.125, 0., 0.1875, 0.875, 0.5, 0.8125];
    block.shapes = Some(shape(vec![body, [0.16, 0.5, 0.46, 0.84, 0.84, 0.54]]));
    block.collision_shapes = Some(shape(vec![body]));
    e.blocks.push(block);
}

pub(super) fn register(r: &mut dyn Registrar) {
    let key = r.block_key(ID);
    let slots: Vec<_> = (0..SLOTS).collect();
    r.block_container(
        &key,
        ModContainer {
            slots: SLOTS,
            faces: std::array::from_fn(|_| slots.clone()),
            inputs: slots.clone(),
            outputs: slots,
            menu: Some(ID.into()),
        },
    );
    let ty = r.block_entity_type(ID).blocks(&[ID]).build();
    let item = r.item_key(ID);
    let _ = r.block_entity_part(&ty, Basket(item));
    r.menu_part(ID, Basket(item));
    r.item_part(item, Basket(item));
}

struct Basket(ItemKey);

// Block both direct clicks and quick moves, as well as automation (below).
#[mod_api::horizon_part]
impl MenuPart for Basket {
    fn menu_slot_rules(&self, _: &dyn Host, e: &mut MenuSlotRulesEvent) {
        if e.container == MenuContainer::Main && e.stack.item() == self.0 {
            e.may_place = false;
        }
    }
}
#[mod_api::horizon_part]
impl ItemPart for Basket {
    fn can_fit_inside_container_items(
        &self,
        _: &dyn LoopContext,
        e: &mut CanFitInsideContainerItemsEvent,
    ) {
        e.fits = false;
    }
}

#[mod_api::horizon_part]
impl BlockPart for Basket {
    fn on_destroyed_by_player(
        &self,
        h: &mut dyn ServerHost,
        e: &mut OnDestroyedByPlayerEvent,
    ) -> Option<bool> {
        let p = h.player(e.player)?;
        let level = p.level(h)?;
        let Some(packed) = h
            .block_entity(level, e.pos)
            .and_then(|be| pack(h, |slot| be.item_slot(h, slot).ok()))
        else {
            return Some(false);
        };
        // Finish the snapshot before the write, and suppress the normal
        // container spill. The block_drops hook skips the empty basket.
        let air = h.block_state_id("minecraft:air")?;
        let flags = BlockUpdateFlags::CLIENTS
            | BlockUpdateFlags::NEIGHBORS
            | BlockUpdateFlags::SKIP_BLOCK_ENTITY_SIDE_EFFECTS;
        Some(pick_up(
            h,
            packed,
            e.will_harvest,
            |h, _, stack| p.give_stack(h, stack).map_err(|_| ()),
            |h| level.set_block(h, e.pos, air, flags) == Ok(true),
        ))
    }

    fn set_placed_by(&self, h: &mut dyn ServerHost, e: &mut SetPlacedByEvent) {
        let Some(items) = e.stack.and_then(|s| saved_items(h, s)) else {
            return;
        };
        if items.is_empty() {
            return;
        }
        let be = h.block_entity(e.level, e.pos);
        let [x, y, z] = e.pos.map(|v| f64::from(v) + 0.5);
        restore(
            h,
            items,
            |h, tx, slot, stack| {
                be.ok_or(())?
                    .set_item_slot(h, tx, slot, Some(stack.clone()))
                    .map(|_| ())
                    .map_err(|_| ())
            },
            |h, stack| {
                let _ = e.level.spawn_item(h, x, y, z, stack, 0);
            },
        );
    }
}
#[mod_api::horizon_part]
impl BlockEntityPart for Basket {
    fn can_place_item(&self, e: &mut CanPlaceItemEvent) -> Option<bool> {
        Some(e.stack.item() != self.0)
    }
    fn block_entity(&self, _: LevelSide, _: &mut BlockEntityEvent) -> Option<Compound> {
        Some(Compound::default())
    }
    fn screen(&self, _: &dyn Host, _: &mut ScreenEvent) -> Option<Screen> {
        Some(Screen {
            width: 176.,
            height: 132.,
            slots: (0..SLOTS)
                .map(|i| Some([17. + 18. * i as f32, 18.]))
                .collect(),
            inventory_x: 8.,
            inventory_y: 50.,
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests;

#[test]
fn menu_matches_inventory() {
    let menu: serde_json::Value = serde_json::from_str(include_str!(
        "../../data/civilization/horizon/menu/gathering_basket.json"
    ))
    .unwrap();
    assert_eq!(menu["slots"], SLOTS);
}

#[test]
fn sparse_and_legacy_slots_do_not_overwrite_each_other() {
    let slot = |n| Tag::compound([("Slot", Tag::Byte(n))]);
    let old = Tag::Compound(Compound::default());
    let sparse = [slot(2), slot(7)];
    let dense = [old.clone(), old.clone()];
    let indices = |tags: &[Tag]| {
        slots(tags)
            .unwrap()
            .into_iter()
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    };
    assert_eq!(indices(&sparse), [2, 7]);
    assert_eq!(indices(&dense), [0, 1]);
    assert!(slots(&[slot(1), old]).is_none());
    assert!(slots(&[slot(-1)]).is_none());
    assert!(slots(&[slot(8)]).is_none());
}
