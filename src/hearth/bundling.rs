//! Pack in the inventory grid and unpack in either crafting grid.
use super::{BUNDLE, WOOD};
use mod_api::*;
use std::{collections::BTreeMap, sync::Mutex};

#[derive(Clone, Copy)]
struct BundleRecipe {
    wood: ItemKey,
    cord: ItemKey,
    bundle: ItemKey,
}

pub fn register(r: &mut dyn Registrar) {
    let recipe = BundleRecipe {
        wood: r.item_key(WOOD),
        cord: r.item_key(crate::tools::FIBER_CORD_ID),
        bundle: r.item_key(BUNDLE),
    };
    r.item_part(recipe.bundle, Unpack(recipe.cord));
    r.register_crafting_recipe_serializer(BUNDLE, recipe);
}

pub(crate) const STACK: u32 = 8;
pub(crate) const MAX: u8 = super::PILES.len() as u8;
pub(crate) const GROUPS: &str = "civilization:firewood_groups";
const DATA: &str = "minecraft:custom_data";

fn read_groups(data: Option<&Compound>) -> u8 {
    match data.and_then(|d| d.get(&GROUPS.into())) {
        Some(Tag::Int(n)) if (1..=i32::from(MAX)).contains(n) => *n as u8,
        _ => 1,
    }
}

fn custom_data(s: &ItemStack) -> Option<&Compound> {
    match s.components()?.as_nbt().get(&DATA.into())? {
        Tag::Compound(data) => Some(data),
        _ => None,
    }
}

pub(crate) fn groups(s: &ItemStack) -> u8 {
    read_groups(custom_data(s))
}

fn resize(mut next: ItemStack, n: u8) -> Option<ItemStack> {
    if !(1..=MAX).contains(&n) {
        return None;
    }
    let mut data = custom_data(&next).cloned().unwrap_or_default();
    data.insert(GROUPS.into(), Tag::Int(n.into()));
    let Tag::Compound(patch) = Tag::compound([(DATA, Tag::Compound(data))]) else {
        unreachable!()
    };
    next.apply_components(&patch).ok()?;
    Some(next)
}

pub(crate) fn bundle(key: ItemKey, n: u8) -> Option<ItemStack> {
    resize(ItemStack::of(key), n)
}

pub(crate) fn tooltip(e: &mut ItemTooltipEvent) {
    if super::KEYS
        .get()
        .is_some_and(|k| e.stack.item() == k.bundle)
    {
        let n = groups(e.stack);
        let args = vec![
            Text::literal(n.to_string()),
            Text::literal((u32::from(n) * STACK).to_string()),
        ];
        e.lines.push((
            Text::translate("tooltip.civilization.firewood_groups", args),
            u32::MAX,
        ));
    }
}

// One cord or existing bundle, plus one to three whole stacks in the 2x2 grid.
fn packed_size(base: u8, added: u8) -> Option<u8> {
    let total = base.checked_add(added)?;
    (added > 0 && total <= MAX).then_some(total)
}

fn pack<'a>(
    cells: impl Iterator<Item = &'a ItemStack>,
    wood: ItemKey,
    cord: ItemKey,
    bundle: ItemKey,
) -> Option<ItemStack> {
    let mut base = None;
    let mut added = 0;
    for s in cells {
        if s.item() == wood && s.count() == STACK {
            added += 1;
        } else if base.is_none() && s.item() == cord {
            base = Some((ItemStack::of(bundle), 0));
        } else if base.is_none() && s.item() == bundle && s.count() == 1 {
            base = Some((s.clone(), groups(s)));
        } else {
            return None;
        }
    }
    let (stack, n) = base?;
    resize(stack, packed_size(n, added)?)
}

#[derive(Clone, Copy)]
// The ordinary shapeless recipe yields one stack. Leave the smaller bundle
// (or its cord) in the grid, including when the player shift-clicks.
struct Unpack(ItemKey);

#[mod_api::horizon_part]
impl ItemPart for Unpack {
    fn crafting_remainder(&self, _: &dyn Host, e: &mut CraftingRemainderEvent) {
        *e.remainder = match groups(e.stack) {
            1 => Some(ItemStack::of(self.0)),
            n => resize(e.stack.clone(), n - 1),
        };
    }
}

impl CraftingRecipeKind for BundleRecipe {
    type Value = u8;
    fn codec(&self) -> Option<CraftingRecipeCodec<u8>> {
        Some(CraftingRecipeCodec::wire())
    }
    fn decode(&self, _: &str) -> Result<u8, String> {
        Ok(1)
    }
    fn write(&self, _: &u8) -> Result<String, String> {
        Ok("{}".into())
    }
    fn matches(&self, value: &u8, grid: CraftingGrid) -> bool {
        self.assemble(value, grid).is_some()
    }
    fn assemble(&self, _: &u8, grid: CraftingGrid) -> Option<ItemStack> {
        if grid.width != 2 || grid.height != 2 {
            return None;
        }
        pack(
            grid.cells.iter().flatten(),
            self.wood,
            self.cord,
            self.bundle,
        )
    }
    fn remaining_items(&self, _: &u8, grid: CraftingGrid) -> Option<Vec<Option<ItemStack>>> {
        // Packing consumes the previous bundle, never unpack it as a side effect.
        Some(vec![None; grid.cells.len()])
    }
}

// A cancelled container click resends the pre-click menu. Run the actual
// transfer outside that player turn, when crafting_changed is available.

#[derive(Clone, Copy)]
enum Target {
    Cursor,
    Inventory,
}

static PENDING: Mutex<BTreeMap<u128, Target>> = Mutex::new(BTreeMap::new());

pub fn reset() {
    PENDING.lock().unwrap().clear();
}

pub fn take(h: &mut dyn ServerHost, e: &ContainerClickEvent) -> Flow {
    if e.window != 0 || e.slot != 0 || e.cancelled {
        return Flow::Continue;
    }
    let Some(keys) = super::KEYS.get() else {
        return Flow::Continue;
    };
    let live = h
        .player(e.player)
        .and_then(|p| p.container_menu(h))
        .and_then(|m| m.slot(h, 0))
        .flatten();
    let Some(result) = live.as_ref().or(e.clicked) else {
        return Flow::Continue;
    };
    if result.item() != keys.bundle {
        return Flow::Continue;
    }
    let target = match e.mode {
        0 if e.carried.is_none() => Target::Cursor,
        1 => Target::Inventory,
        _ => return Flow::Cancel,
    };
    PENDING.lock().unwrap().entry(e.player).or_insert(target);
    Flow::Cancel
}

pub fn flush(h: &mut dyn ServerHost) {
    let requests = std::mem::take(&mut *PENDING.lock().unwrap());
    for (uuid, target) in requests {
        let Some(p) = h.player(uuid) else { continue };
        if p.is_spectator(h) != Some(false) {
            continue;
        }
        let Some(menu) = p.container_menu(h) else {
            continue;
        };
        if menu.container_id(h) != Some(0) {
            continue;
        }
        let result = prepare(h, menu, target).and_then(|order| {
            order.commit(h, |h, item| {
                p.crafting_changed(h);
                crate::journal::master(h, p, item);
            })
        });
        if let Err(message) = result {
            p.crafting_changed(h);
            let _ = p.action_bar(h, crate::lang::tr(message));
        }
    }
}

struct Packing {
    inputs: Vec<(ItemPlace, ItemStack)>,
    wood: ItemKey,
    packed: ItemStack,
    dest: ItemPlace,
}

fn prepare(h: &dyn ServerHost, menu: MenuRef, target: Target) -> Result<Packing, &'static str> {
    let keys = super::KEYS
        .get()
        .ok_or("action.civilization.bundle.unregistered")?;
    let mut inputs = Vec::new();
    for slot in 1..=4 {
        if let Some(s) = menu
            .slot(h, slot)
            .ok_or("action.civilization.bundle.grid")?
        {
            inputs.push((ItemPlace::MenuSlot { menu, slot }, s));
        }
    }
    let packed = pack(
        inputs.iter().map(|(_, s)| s),
        keys.wood,
        keys.cord,
        keys.bundle,
    )
    .ok_or("action.civilization.bundle.full_stacks")?;
    let dest = match target {
        Target::Cursor if menu.carried(h) == Some(None) => ItemPlace::PlayerCursor { menu },
        Target::Cursor => return Err("action.civilization.bundle.cursor"),
        Target::Inventory => ItemPlace::MenuSlot {
            menu,
            slot: (9..45)
                .rev()
                .find(|&slot| menu.slot(h, slot) == Some(None))
                .ok_or("action.civilization.bundle.inventory")?,
        },
    };
    Ok(Packing {
        inputs,
        wood: keys.wood,
        packed,
        dest,
    })
}

impl Packing {
    // The menu snapshot may have gone stale. Even a partial extraction must
    // be undone, and the journal must only see a committed craft.
    fn commit(
        self,
        h: &mut dyn ServerHost,
        on_crafted: impl FnOnce(&mut dyn ServerHost, &'static str),
    ) -> Result<(), &'static str> {
        h.transaction(|h, tx| {
            for (source, s) in self.inputs {
                let amount = if s.item() == self.wood { s.count() } else { 1 };
                if source.extract(h, tx, &ItemResource::of(&s), amount) != amount {
                    return Err("action.civilization.bundle.extract");
                }
            }
            if self.dest.insert(h, tx, &ItemResource::of(&self.packed), 1) != 1 {
                return Err("action.civilization.bundle.insert");
            }
            Ok(())
        })?;
        on_crafted(h, BUNDLE);
        Ok(())
    }
}

#[cfg(test)]
impl crate::test_world::TestWorld {
    pub fn pack_firewood(&mut self, player: u128) -> Option<i32> {
        let recipe = BundleRecipe {
            wood: self.key(WOOD),
            cord: self.key(crate::tools::FIBER_CORD_ID),
            bundle: self.key(BUNDLE),
        };
        let grid = self.grid(player);
        let packed = recipe.assemble(&1, grid.clone())?;
        let slot = self.free_slot(player)?;
        let inputs = grid
            .cells
            .into_iter()
            .enumerate()
            .filter_map(|(i, s)| Some((self.grid_item(player, i), s?)))
            .collect();
        let order = Packing {
            inputs,
            wood: recipe.wood,
            packed,
            dest: ItemPlace::PlayerSlot { player, slot },
        };
        let mut learned = None;
        order
            .commit(&mut self.host, |_, id| learned = Some(id))
            .ok()?;
        self.master(player, learned?, None);
        Some(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::testing::FakeHost;

    fn setup() -> (FakeHost, BundleRecipe) {
        let (host, [wood, cord, bundle]) =
            crate::test_items([WOOD, crate::tools::FIBER_CORD_ID, BUNDLE]);
        (host, BundleRecipe { wood, cord, bundle })
    }

    fn grid(cells: [Option<ItemStack>; 4]) -> CraftingGrid {
        CraftingGrid::new(2, 2, cells.into()).unwrap()
    }

    // FakeHost exposes transactional player slots and containers, but no
    // MenuRef. Back the grid with slots 1/2 and the cursor with one slot.
    const CURSOR: [i32; 3] = [0, 64, 0];

    fn pending(host: &mut FakeHost, recipe: BundleRecipe, target: Target) -> Packing {
        let player = host.join(1, 1);
        let slot = |slot| ItemPlace::PlayerSlot { player: 1, slot };
        let cord = ItemStack::new(recipe.cord, 2).unwrap();
        let wood = ItemStack::new(recipe.wood, 8).unwrap();
        player.slots.insert(1, cord.clone());
        player.slots.insert(2, wood.clone());
        player.slots.insert(12, ItemStack::of(recipe.wood));
        host.level.block_entity(CURSOR).with_items(1);
        Packing {
            packed: recipe
                .assemble(
                    &1,
                    grid([Some(cord.clone()), Some(wood.clone()), None, None]),
                )
                .unwrap(),
            inputs: vec![(slot(1), cord), (slot(2), wood)],
            wood: recipe.wood,
            dest: match target {
                Target::Cursor => ItemPlace::BlockEntity {
                    level: host.level.level(),
                    pos: CURSOR,
                    side: None,
                    slot: 0,
                },
                Target::Inventory => slot(9),
            },
        }
    }

    fn cursor(host: &FakeHost) -> &Option<ItemStack> {
        &host
            .level
            .block_entity_at(CURSOR)
            .unwrap()
            .items
            .as_ref()
            .unwrap()
            .slots[0]
    }

    fn assert_rollback(host: &mut FakeHost, order: Packing, reason: &str) {
        let before = host.players.get(1).unwrap().slots.clone();
        let carried = cursor(host).clone();
        let result = order.commit(host, |_, id| panic!("uncommitted craft awarded {id}"));
        assert_eq!(result, Err(reason));
        assert_eq!(host.players.get(1).unwrap().slots, before);
        assert!(host.players.get(1).unwrap().given.is_empty());
        assert_eq!(*cursor(host), carried);
        assert_eq!(host.journal.closed().last(), Some(&(1, false)));
        assert_eq!(host.journal.depth(), 0);
    }

    #[test]
    fn a_short_second_extraction_restores_the_cord_and_every_piece_of_wood() {
        let (mut host, recipe) = setup();
        for count in 0..8 {
            let order = pending(&mut host, recipe, Target::Inventory);
            let slots = &mut host.players.get_mut(1).unwrap().slots;
            slots.remove(&2);
            if let Some(wood) = ItemStack::new(recipe.wood, count) {
                slots.insert(2, wood);
            }
            assert_rollback(&mut host, order, "action.civilization.bundle.extract");
        }
    }

    #[test]
    fn a_cursor_filled_after_preview_rolls_back_both_extractions() {
        let (mut host, recipe) = setup();
        let order = pending(&mut host, recipe, Target::Cursor);
        host.level
            .block_entity(CURSOR)
            .items
            .as_mut()
            .unwrap()
            .slots[0] = Some(ItemStack::of(recipe.wood));
        assert_rollback(&mut host, order, "action.civilization.bundle.insert");
    }

    #[test]
    fn a_committed_bundle_goes_to_one_destination_and_earns_mastery_once() {
        let (mut host, recipe) = setup();
        for target in [Target::Cursor, Target::Inventory] {
            let order = pending(&mut host, recipe, target);
            let mut learned = vec![];
            order
                .commit(&mut host, |h, id| {
                    assert!(h.transaction_current().is_none());
                    learned.push(id);
                })
                .unwrap();
            assert_eq!(learned, [BUNDLE]);
            let player = host.players.get(1).unwrap();
            assert_eq!(player.slots[&1], ItemStack::of(recipe.cord));
            assert!(!player.slots.contains_key(&2));
            assert_eq!(player.slots[&12], ItemStack::of(recipe.wood));
            assert!(player.given.is_empty());
            let result = bundle(recipe.bundle, 1);
            let inventory = player.slots.get(&9).cloned();
            match target {
                Target::Cursor => assert_eq!((cursor(&host).clone(), inventory), (result, None)),
                Target::Inventory => assert_eq!((cursor(&host).clone(), inventory), (None, result)),
            }
        }
    }

    #[test]
    fn only_a_whole_stack_of_eight_counts_as_a_group() {
        let (_, recipe) = setup();
        for count in 1..=9 {
            let input = grid([
                ItemStack::new(recipe.wood, count),
                None,
                Some(ItemStack::of(recipe.cord)),
                None,
            ]);
            assert_eq!(recipe.matches(&1, input), count == 8, "{count} pieces");
        }
    }

    #[test]
    fn packing_requires_firewood_and_one_cord_or_one_unfilled_bundle() {
        let (_, recipe) = setup();
        let wood = || ItemStack::new(recipe.wood, 8);
        let cord = || Some(ItemStack::of(recipe.cord));
        let old = || bundle(recipe.bundle, 1);
        for cells in [
            [wood(), None, None, None],
            [wood(), cord(), cord(), None],
            [wood(), cord(), old(), None],
            [wood(), old(), old(), None],
            [wood(), bundle(recipe.bundle, 4), None, None],
            [old(), None, None, None],
        ] {
            assert!(!recipe.matches(&1, grid(cells.clone())), "{cells:?}");
        }
    }

    #[test]
    fn packing_is_exclusive_to_the_two_by_two_inventory_grid() {
        let (_, recipe) = setup();
        for (width, height) in [(1, 2), (2, 1), (2, 2), (2, 3), (3, 2), (3, 3)] {
            let mut cells = vec![None; (width * height) as usize];
            cells[0] = ItemStack::new(recipe.wood, 8);
            cells[1] = Some(ItemStack::of(recipe.cord));
            let input = CraftingGrid::new(width, height, cells).unwrap();
            assert_eq!(
                recipe.matches(&1, input),
                (width, height) == (2, 2),
                "{width}x{height}"
            );
        }
    }

    #[test]
    fn repacking_and_unpacking_return_each_group_and_only_one_cord() {
        let (host, recipe) = setup();
        let wood = || ItemStack::new(recipe.wood, 8);
        let cord = ItemStack::of(recipe.cord);
        let start = grid([Some(cord.clone()), wood(), wood(), wood()]);
        let three = recipe.assemble(&1, start).unwrap();
        assert_eq!(groups(&three), 3);
        let top_up = grid([wood(), None, None, Some(three)]);
        let mut current = recipe.assemble(&1, top_up.clone()).unwrap();
        assert_eq!(recipe.remaining_items(&1, top_up), Some(vec![None; 4]));

        for remaining in (1..=4).rev() {
            assert_eq!(current.item(), recipe.bundle);
            assert_eq!(current.count(), 1);
            assert_eq!(groups(&current), remaining);
            let mut remainder = None;
            Unpack(recipe.cord).crafting_remainder(
                &host,
                &mut CraftingRemainderEvent {
                    stack: &current,
                    remainder: &mut remainder,
                },
            );
            current = remainder.expect("expected a smaller bundle or its cord");
        }
        assert_eq!(current, cord);
    }

    #[test]
    fn extra_groups_must_fit_the_bundle() {
        for n in 0..MAX {
            assert_eq!(packed_size(n, 1), Some(n + 1));
        }
        assert_eq!(packed_size(1, 3), Some(4));
        assert_eq!(packed_size(2, 3), None);
        assert_eq!(packed_size(4, 1), None);
        assert_eq!(packed_size(2, 0), None);
    }
    #[test]
    fn saved_groups_round_trip_and_legacy_bundles_hold_one_stack() {
        assert_eq!(u32::from(MAX) * STACK, 32);
        assert_eq!(read_groups(None), 1);
        for n in 1..=MAX {
            let Tag::Compound(data) = Tag::compound([(GROUPS, Tag::Int(n.into()))]) else {
                unreachable!()
            };
            assert_eq!(read_groups(Some(&data)), n);
        }
    }

    #[test]
    fn invalid_saved_group_counts_cannot_create_extra_wood_or_empty_a_bundle() {
        for n in [-1, 0, 5, 256, i32::MAX] {
            let data = Compound::from([(GROUPS.into(), Tag::Int(n))]);
            assert_eq!(read_groups(Some(&data)), 1, "saved count {n}");
        }
    }
}
