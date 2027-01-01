//! Prepare a single craft with normal inventory clicks. Neither the result,
//! equipment nor the offhand is a source or destination.
use super::*;
use crate::hearth::bundling;
use mod_api::{MenuClick, MenuRef, MouseButton};

pub(super) struct Request {
    pub menu: MenuRef,
    pub method: &'static Method,
    pub alternatives: [usize; 4],
}

// Button callbacks have a read-only host. Submit on the next frame, without
// holding the journal mutex while inventory callbacks may fire.
pub(crate) fn frame(h: &mut dyn ClientHost) {
    let Some(request) = with(|s| s.pending.take()) else {
        return;
    };
    match request.submit(h) {
        Ok(()) => close(),
        Err(reason) => with(|s| s.error = Some(reason)),
    }
}

const BAG: std::ops::Range<usize> = 9..45;
const INVALID: &str = "fill.invalid";
const MISSING: &str = "fill.missing";

fn pickup(slot: usize, button: MouseButton) -> MenuClick {
    MenuClick::Pickup {
        slot: Some(slot),
        button,
    }
}

impl Request {
    fn submit(&self, h: &mut dyn ClientHost) -> Result<(), &'static str> {
        let menu = self.menu;
        if h.screen_menu() != Some(menu) || menu.inventory_type(h).as_deref() != Some("inventory") {
            return Err(INVALID);
        }
        if menu.carried(h) != Some(None) {
            return Err("fill.cursor");
        }
        let mut slots = vec![None; BAG.end];
        for i in (1..=4).chain(BAG) {
            slots[i] = menu.slot(h, i).ok_or(INVALID)?;
        }
        let clicks = plan(
            self.method,
            self.alternatives,
            slots,
            |id| icon(h, id),
            |i, s| menu.slot_holds(h, i, s).unwrap_or(0),
        )?;
        if clicks.is_empty() || menu.click(h, &clicks) {
            Ok(())
        } else {
            Err(INVALID)
        }
    }
}

fn ingredients(
    method: &Method,
    alternatives: [usize; 4],
    slots: &[Option<ItemStack>],
    key: impl Fn(&str) -> Option<ItemKey>,
) -> Result<[Option<Need>; 4], &'static str> {
    let grid = method.grid();
    let choose = |(group, count): (usize, u32), reserved: &[Option<Need>]| {
        Need::choose(
            &method.inputs[group],
            alternatives[group],
            count,
            method.action == "pack",
            slots,
            reserved,
            &key,
        )
    };
    // Reserve exact matches first. A stick in the first torch cell must
    // not displace firewood already in another cell when the bag is full.
    let mut needs = [const { None }; 4];
    for (i, cell) in grid.into_iter().enumerate() {
        if let (Some(cell), Some(stack)) = (cell, &slots[i + 1]) {
            needs[i] = choose(cell, &[]).filter(|need| need.exact(stack));
        }
    }
    for (i, cell) in grid.into_iter().enumerate() {
        if let Some(cell) = cell
            && needs[i].is_none()
        {
            needs[i] = Some(choose(cell, &needs).ok_or(MISSING)?);
        }
    }
    Ok(needs)
}

// Work on a snapshot. Only a complete plan may reach MenuRef::click.
fn plan(
    method: &Method,
    alternatives: [usize; 4],
    mut slots: Vec<Option<ItemStack>>,
    key: impl Fn(&str) -> Option<ItemKey>,
    capacity: impl Fn(usize, &ItemStack) -> u32,
) -> Result<Vec<MenuClick>, &'static str> {
    let needs = ingredients(method, alternatives, &slots, key)?;
    let mut clicks = vec![];
    // Park other stacks in the bag so they can be used again.
    for (i, need) in needs.iter().enumerate() {
        let square = i + 1;
        if let (Some(need), Some(stack)) = (need, &slots[square])
            && need.exact(stack)
        {
            continue;
        }
        let Some(stack) = slots[square].take() else {
            continue;
        };
        let target = BAG
            .clone()
            .find(|&j| {
                slots[j].as_ref().is_some_and(|s| {
                    s.is_stackable_with(&stack) && capacity(j, &stack) >= s.count() + stack.count()
                })
            })
            .or_else(|| {
                BAG.clone()
                    .find(|&j| slots[j].is_none() && capacity(j, &stack) >= stack.count())
            })
            .ok_or("fill.space")?;
        clicks.push(pickup(square, MouseButton::Left));
        clicks.push(pickup(target, MouseButton::Left));
        if let Some(other) = slots[target].as_mut() {
            other.grow(stack.count()).map_err(|_| INVALID)?;
        } else {
            slots[target] = Some(stack);
        }
    }
    for (i, need) in needs.into_iter().enumerate() {
        if let Some(need) = need
            && slots[i + 1].is_none()
        {
            let square = i + 1;
            need.place(square, &mut slots, &mut clicks, |s| capacity(square, s))?;
        }
    }
    Ok(clicks)
}

struct Need {
    key: ItemKey,
    count: u32,
    partial: bool,
}
impl Need {
    // Prefer the displayed ingredient (including a right-click choice), then
    // try the recipe's other members in catalogue order. Include the grid so
    // a matching tool already in place need not move through a full bag.
    fn choose(
        input: &Slot,
        preferred: usize,
        count: u32,
        packing: bool,
        slots: &[Option<ItemStack>],
        reserved: &[Option<Need>],
        key: impl Fn(&str) -> Option<ItemKey>,
    ) -> Option<Self> {
        let preferred = preferred % input.ids.len();
        std::iter::once(preferred)
            .chain((0..input.ids.len()).filter(|&i| i != preferred))
            .find_map(|i| {
                let id = &input.ids[i];
                let need = Self {
                    key: key(id)?,
                    count,
                    partial: packing && id == "civilization:firewood_bundle",
                };
                // One stack can supply several cells. Include items kept in
                // the grid in both the stock and the reservations.
                let stock: u32 = (1..=4)
                    .chain(BAG)
                    .filter_map(|j| slots[j].as_ref())
                    .filter(|s| need.matches(s))
                    .map(ItemStack::count)
                    .sum();
                let used: u32 = reserved
                    .iter()
                    .flatten()
                    .filter(|other| other.key == need.key)
                    .map(|other| other.count)
                    .sum();
                (stock >= used + count).then_some(need)
            })
    }

    fn matches(&self, stack: &ItemStack) -> bool {
        stack.item() == self.key && (!self.partial || bundling::groups(stack) < bundling::MAX)
    }

    fn exact(&self, stack: &ItemStack) -> bool {
        self.matches(stack) && stack.count() == self.count
    }

    fn place(
        &self,
        square: usize,
        slots: &mut [Option<ItemStack>],
        clicks: &mut Vec<MenuClick>,
        capacity: impl Fn(&ItemStack) -> u32,
    ) -> Result<(), &'static str> {
        // A cell containing eight firewood can draw from multiple stacks,
        // but only stacks with identical components can share that cell.
        let sample = slots[BAG]
            .iter()
            .flatten()
            .find(|s| {
                self.matches(s)
                    && capacity(s) >= self.count
                    && slots[BAG]
                        .iter()
                        .flatten()
                        .filter(|v| v.is_stackable_with(s))
                        .map(ItemStack::count)
                        .sum::<u32>()
                        >= self.count
            })
            .ok_or(MISSING)?
            .clone();
        let mut left = self.count;
        for i in BAG {
            let Some(s) = &slots[i] else { continue };
            if !s.is_stackable_with(&sample) {
                continue;
            }
            clicks.push(pickup(i, MouseButton::Left));
            if s.count() <= left {
                left -= s.count();
                clicks.push(pickup(square, MouseButton::Left));
                slots[i] = None;
            } else {
                for _ in 0..left {
                    clicks.push(pickup(square, MouseButton::Right));
                }
                clicks.push(pickup(i, MouseButton::Left));
                slots[i] = slots[i].take().unwrap().shrink(left);
                left = 0;
            }
            if left == 0 {
                return Ok(());
            }
        }
        Err(MISSING)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{prelude::ItemsHost, testing::FakeHost};

    const WOOD: &str = "civilization:firewood";
    const CORD: &str = "civilization:fiber_cord";
    const STICK: &str = "minecraft:stick";

    fn plan_torch(
        host: &FakeHost,
        slots: &[Option<ItemStack>],
        choices: [usize; 4],
    ) -> Result<Vec<MenuClick>, &'static str> {
        let torch = methods()
            .iter()
            .find(|m| m.related("civilization:bundle_torch", false) && m.inputs.len() == 4)
            .unwrap();
        let wood = icon(host, WOOD).unwrap();
        plan(
            torch,
            choices,
            slots.to_vec(),
            |id| icon(host, id),
            |_, stack| {
                if stack.item() == wood { 8 } else { 1 }
            },
        )
    }

    // Apply the permitted inventory gestures to the original snapshot. The
    // planner's scratch slots alone cannot tell us what the clicks will move.
    fn replay(slots: &mut [Option<ItemStack>], clicks: Vec<MenuClick>) {
        let mut cursor: Option<ItemStack> = None;
        for click in clicks {
            let MenuClick::Pickup {
                slot: Some(i),
                button,
            } = click
            else {
                panic!("unexpected inventory action {click:?}");
            };
            assert!((1..=4).contains(&i) || (9..45).contains(&i), "slot {i}");
            if let Some(held) = cursor.take() {
                let count = if button == MouseButton::Right {
                    1
                } else {
                    held.count()
                };
                if let Some(stack) = &mut slots[i] {
                    assert!(stack.is_stackable_with(&held), "slot {i}");
                    stack.grow(count).unwrap();
                    cursor = held.shrink(count);
                } else {
                    let split = held.split(count);
                    slots[i] = split.taken;
                    cursor = split.remainder;
                }
            } else {
                assert_eq!(button, MouseButton::Left);
                cursor = slots[i].take();
            }
        }
        assert!(cursor.is_none(), "item left on the cursor: {cursor:?}");
    }

    impl crate::test_world::TestWorld {
        pub fn fill(
            &mut self,
            player: u128,
            action: &str,
            output: &str,
        ) -> Result<(), &'static str> {
            let recipe = methods()
                .iter()
                .find(|m| m.action == action && m.related(output, false))
                .expect("missing journal recipe");
            let mut slots = vec![None; BAG.end];
            slots[1..=4].clone_from_slice(&self.grid(player).cells);
            let player_slot = |i: usize| (i % 36) as i32;
            for i in BAG {
                slots[i] = self.slot(player, player_slot(i)).cloned();
            }
            let clicks = plan(
                recipe,
                [0; 4],
                slots.clone(),
                |id| icon(&self.host, id),
                |_, stack| self.host.max_stack_size(stack.item()).unwrap(),
            )?;
            replay(&mut slots, clicks);
            self.set_grid(player, slots[1..=4].to_vec());
            let bag = &mut self.host.players.get_mut(player).unwrap().slots;
            for i in BAG {
                bag.remove(&player_slot(i));
                if let Some(item) = slots[i].take() {
                    bag.insert(player_slot(i), item);
                }
            }
            Ok(())
        }
    }

    #[test]
    fn all_torch_choices_conserve_each_material_and_only_fail_when_short() {
        let (host, [wood, stick, cord]) = crate::test_items([WOOD, STICK, CORD]);
        let totals = |slots: &[Option<ItemStack>]| {
            [wood, stick, cord].map(|key| {
                slots
                    .iter()
                    .flatten()
                    .filter(|s| s.item() == key)
                    .map(ItemStack::count)
                    .sum::<u32>()
            })
        };
        for pieces in 0..=8 {
            for sticks in 0..=3 {
                for mask in 0..8 {
                    let mut slots = vec![None; BAG.end];
                    slots[9] = ItemStack::new(wood, pieces);
                    slots[10..10 + sticks].fill(Some(ItemStack::of(stick)));
                    slots[44] = Some(ItemStack::of(cord));
                    let before = totals(&slots);
                    let choices = std::array::from_fn(|i| (mask >> i) & 1);
                    let case = (pieces, sticks, choices);
                    let plan = plan_torch(&host, &slots, choices);
                    if pieces as usize + sticks < 3 {
                        assert_eq!(plan, Err("fill.missing"), "{case:?}");
                        continue;
                    }
                    replay(&mut slots, plan.unwrap_or_else(|e| panic!("{case:?} {e}")));
                    assert_eq!(totals(&slots), before, "{case:?}");
                    assert_eq!(slots[4], Some(ItemStack::of(cord)), "{case:?}");
                    assert!(
                        slots[1..=3].iter().all(|cell| cell
                            .as_ref()
                            .is_some_and(|s| s.count() == 1 && [wood, stick].contains(&s.item()))),
                        "{case:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn torch_fill_uses_each_available_piece_only_once_before_substituting_sticks() {
        let (host, [wood, stick, cord]) = crate::test_items([WOOD, STICK, CORD]);
        let mut slots = vec![None; BAG.end];
        slots[9] = Some(ItemStack::of(wood));
        slots[10] = Some(ItemStack::of(stick));
        slots[11] = Some(ItemStack::of(stick));
        slots[12] = Some(ItemStack::of(cord));

        let clicks = plan_torch(&host, &slots, [0; 4]).unwrap();
        replay(&mut slots, clicks);

        assert_eq!(
            slots[1..=4],
            [wood, stick, stick, cord].map(|key| Some(ItemStack::of(key)))
        );
        assert!(slots[BAG].iter().all(Option::is_none));
    }

    #[test]
    fn an_already_filled_mixed_torch_needs_no_spare_slot() {
        let (host, [wood, stick, cord]) = crate::test_items([WOOD, STICK, CORD]);
        let mut slots = vec![None; BAG.end];
        slots[BAG].fill(Some(ItemStack::of(cord)));
        for grid in [
            [stick, wood, wood, cord],
            [wood, stick, wood, cord],
            [wood, wood, stick, cord],
        ] {
            slots[1..=4].clone_from_slice(&grid.map(|key| Some(ItemStack::of(key))));
            let clicks = plan_torch(&host, &slots, [0; 4]);
            assert_eq!(clicks, Ok(vec![]), "{grid:?}");
        }
    }

    #[test]
    fn torch_fill_respects_each_manual_choice_when_both_materials_are_available() {
        let (host, [wood, stick, cord]) = crate::test_items([WOOD, STICK, CORD]);
        let mut slots = vec![None; BAG.end];
        slots[9] = ItemStack::new(wood, 3);
        slots[10] = Some(ItemStack::of(stick));
        slots[11] = Some(ItemStack::of(stick));
        slots[12] = Some(ItemStack::of(cord));

        let clicks = plan_torch(&host, &slots, [1, 0, 1, 0]).unwrap();
        replay(&mut slots, clicks);

        assert_eq!(
            slots[1..=4],
            [stick, wood, stick, cord].map(|key| Some(ItemStack::of(key)))
        );
        assert_eq!(slots[9], ItemStack::new(wood, 2));
    }

    #[test]
    fn torch_fill_splits_a_stack_and_returns_the_surplus_to_the_bag() {
        let (host, [wood, cord]) = crate::test_items([WOOD, CORD]);
        let mut slots = vec![None; BAG.end];
        slots[9] = ItemStack::new(wood, 5);
        slots[4] = Some(ItemStack::of(cord));

        let clicks = plan_torch(&host, &slots, [0; 4]).unwrap();
        replay(&mut slots, clicks);

        assert_eq!(
            slots[1..=4],
            [wood, wood, wood, cord].map(|key| Some(ItemStack::of(key)))
        );
        assert_eq!(slots[9], ItemStack::new(wood, 2));
    }

    #[test]
    fn a_missing_final_ingredient_yields_no_partial_plan() {
        let (host, [wood, _]) = crate::test_items([WOOD, CORD]);
        let mut slots = vec![None; BAG.end];
        slots[9] = ItemStack::new(wood, 3);
        assert_eq!(plan_torch(&host, &slots, [0; 4]), Err("fill.missing"));
    }

    #[test]
    fn parking_a_surplus_stack_uses_an_empty_slot_or_merges_only_if_every_piece_fits() {
        let (host, [wood, cord]) = crate::test_items([WOOD, CORD]);
        for held in [0, 5, 6] {
            let mut slots = vec![None; BAG.end];
            slots[1] = ItemStack::new(wood, 3);
            slots[4] = Some(ItemStack::of(cord));
            slots[BAG].fill(Some(ItemStack::of(cord)));
            slots[9] = ItemStack::new(wood, held);
            let clicks = plan_torch(&host, &slots, [0; 4]);
            if held == 6 {
                // Only two more pieces would fit in the eight-piece stack.
                assert_eq!(clicks, Err("fill.space"));
                continue;
            }
            replay(&mut slots, clicks.unwrap());
            assert_eq!(
                slots[1..=4],
                [wood, wood, wood, cord].map(|key| Some(ItemStack::of(key)))
            );
            assert_eq!(slots[9], ItemStack::new(wood, held));
            assert!(slots[10..].iter().all(|s| s == &Some(ItemStack::of(cord))));
        }
    }

    #[test]
    fn a_full_bag_cannot_park_a_misplaced_cord() {
        let (host, [wood, cord]) = crate::test_items([WOOD, CORD]);
        let mut slots = vec![None; BAG.end];
        slots[1] = Some(ItemStack::of(cord));
        slots[BAG].fill(ItemStack::new(wood, 8));
        assert_eq!(plan_torch(&host, &slots, [0; 4]), Err("fill.space"));
    }

    #[test]
    fn interchangeable_ingredients_prefer_the_selection_and_fall_back_to_available_items() {
        let mut host = FakeHost::new();
        let choices: Vec<_> = methods()
            .iter()
            .filter(|m| m.crafting())
            .flat_map(|m| &m.inputs)
            .filter(|input| input.ids.len() > 1)
            .collect();
        let ids = choices
            .iter()
            .flat_map(|g| &g.ids)
            .collect::<std::collections::BTreeSet<_>>();
        host.registries
            .resolve_items(ids.into_iter().map(|id| Identifier::parse(id).unwrap()))
            .unwrap();
        let key = |id: &str| host.item_key(&Identifier::parse(id).unwrap());
        for group in choices {
            assert_eq!(group.count, 1);
            let mut slots = vec![None; BAG.end];
            let select = |preferred, slots: &[Option<ItemStack>]| {
                Need::choose(group, preferred, 1, true, slots, &[], key).map(|need| need.key)
            };
            let first = key(&group.ids[0]).unwrap();
            let second = key(&group.ids[1]).unwrap();
            slots[5] = Some(ItemStack::of(first)); // Never use equipment.
            assert_eq!(select(0, &slots), None);
            slots[44] = Some(ItemStack::of(second));
            assert_eq!(select(0, &slots), Some(second));
            slots[9] = Some(ItemStack::of(first));
            assert_eq!(select(0, &slots), Some(first));
            assert_eq!(select(1, &slots), Some(second));
            slots[2] = slots[44].take();
            assert_eq!(select(1, &slots), Some(second));
            if group.has("civilization:firewood_bundle") {
                slots[2] = bundling::bundle(second, bundling::MAX);
                assert_eq!(select(1, &slots), Some(first));
                slots[9] = None;
                assert_eq!(select(0, &slots), None);
            }
        }
    }

    #[test]
    fn packing_combines_only_compatible_stacks_that_fit_the_cell() {
        let (host, [wood, cord]) = crate::test_items([WOOD, CORD]);
        let pack = methods().iter().find(|m| m.action == "pack").unwrap();
        let fill = |slots, limit| plan(pack, [0; 4], slots, |id| icon(&host, id), |_, _| limit);
        let mut slots = vec![None; BAG.end];
        slots[1] = Some(ItemStack::of(cord));
        slots[9] = ItemStack::new(wood, 3);
        slots[10] = ItemStack::new(wood, 6);
        slots[10].as_mut().unwrap().set_damage(1);
        assert_eq!(fill(slots.clone(), 8), Err("fill.missing"));
        slots[10] = ItemStack::new(wood, 6);
        assert_eq!(fill(slots.clone(), 7), Err("fill.missing"));

        let clicks = fill(slots.clone(), 8).unwrap();
        replay(&mut slots, clicks);

        assert_eq!(slots[1], Some(ItemStack::of(cord)));
        assert_eq!(slots[2], ItemStack::new(wood, 8));
        assert!(slots[9].is_none());
        assert_eq!(slots[10], Some(ItemStack::of(wood)));
    }

    #[test]
    fn a_full_bundle_can_only_be_unpacked() {
        let (host, [wood, bundle]) = crate::test_items([WOOD, "civilization:firewood_bundle"]);
        let mut slots = vec![None; BAG.end];
        slots[9] = bundling::bundle(bundle, 4);
        slots[10] = ItemStack::new(wood, 8);
        let fill = |action: &str, slots| {
            let method = methods().iter().find(|m| m.action == action).unwrap();
            plan(method, [0; 4], slots, |id| icon(&host, id), |_, _| 8)
        };
        assert_eq!(fill("pack", slots.clone()), Err("fill.missing"));
        let clicks = fill("unpack", slots.clone()).unwrap();
        replay(&mut slots, clicks);
        assert_eq!(slots[1], bundling::bundle(bundle, 4));
        assert_eq!(slots[10], ItemStack::new(wood, 8));
        slots[1] = bundling::bundle(bundle, 3);
        let clicks = fill("pack", slots.clone()).unwrap();
        replay(&mut slots, clicks);
        assert_eq!(slots[1], bundling::bundle(bundle, 3));
        assert_eq!(slots[2], ItemStack::new(wood, 8));
    }
}
