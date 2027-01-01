//! Cutting uses standard recipes so both the recipe book and viewers see the inputs.
use super::*;
use crate::rubble::HAMMERSTONES;

struct Cutter(u32);

#[mod_api::horizon_part]
impl ItemPart for Cutter {
    fn crafting_remainder(&self, _: &dyn Host, e: &mut CraftingRemainderEvent) {
        let damage = e.stack.damage().saturating_add(1);
        // Knapped flakes carry a quality-dependent max_damage override.
        let limit = match e
            .stack
            .components()
            .and_then(|c| c.as_nbt().get(&"minecraft:max_damage".into()))
        {
            Some(Tag::Int(n)) if *n > 0 => *n as u32,
            _ => self.0,
        };
        *e.remainder = (damage < limit).then(|| {
            let mut tool = e.stack.clone();
            tool.set_damage(damage);
            tool
        });
    }
}

// Keep wear recipe-specific so griddles still consume their basalt.
struct Crush {
    input: ItemKey,
    output: ItemKey,
    stones: [ItemKey; HAMMERSTONES.len()],
}

pub(crate) const CRUSHING: [(&str, &str); 2] = [
    ("civilization:hazelnut", "civilization:hazelnut_kernel"),
    (FLESH, AMADOU),
];

pub(super) fn register(r: &mut dyn Registrar) {
    for id in crate::tools::FLAKE_IDS
        .iter()
        .chain(crate::tools::KNIFE_IDS)
    {
        let key = r.item_key(id);
        r.item_part(key, Cutter(crate::tools::tool_durability(id)));
    }
    let stones = HAMMERSTONES.map(|id| r.item_key(id));
    for (input, output) in CRUSHING {
        let recipe = Crush {
            input: r.item_key(input),
            output: r.item_key(output),
            stones,
        };
        r.register_crafting_recipe_serializer(output, recipe);
    }
}

impl Crush {
    fn hammer(&self, grid: &CraftingGrid) -> Option<usize> {
        let mut cells = grid
            .cells
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, s.as_ref()?.item())));
        let (i, a) = cells.next()?;
        let (j, b) = cells.next()?;
        if cells.next().is_some() {
            None
        } else if a == self.input && self.stones.contains(&b) {
            Some(j)
        } else if b == self.input && self.stones.contains(&a) {
            Some(i)
        } else {
            None
        }
    }
}

impl CraftingRecipeKind for Crush {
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
    fn matches(&self, _: &u8, grid: CraftingGrid) -> bool {
        self.hammer(&grid).is_some()
    }
    fn assemble(&self, _: &u8, grid: CraftingGrid) -> Option<ItemStack> {
        self.hammer(&grid)?;
        Some(ItemStack::of(self.output))
    }
    fn remaining_items(&self, _: &u8, grid: CraftingGrid) -> Option<Vec<Option<ItemStack>>> {
        let i = self.hammer(&grid)?;
        let mut rem = vec![None; grid.cells.len()];
        let mut tool = grid.cells[i].clone()?;
        let damage = tool.damage().saturating_add(1);
        if damage < 16 {
            tool.set_count(1).ok()?;
            let Tag::Compound(patch) = Tag::compound([
                ("minecraft:max_stack_size", Tag::Int(1)),
                ("minecraft:max_damage", Tag::Int(16)),
            ]) else {
                unreachable!()
            };
            tool.apply_components(&patch).ok()?;
            tool.set_damage(damage);
            rem[i] = Some(tool);
        }
        Some(rem)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cutting_uses_the_flakes_own_limit_and_breaks_on_the_last_use() {
        let (host, [key]) = crate::test_items([crate::tools::FLAKE_IDS[0]]);
        for (limit, damage, after) in [
            (None, 2, Some(3)),
            (Some(0), 2, Some(3)),
            (Some(0), 3, None),
            (Some(-1), 2, Some(3)),
            (Some(2), 1, None),
            (Some(6), 3, Some(4)),
        ] {
            let mut tool = ItemStack::of(key);
            if let Some(n) = limit {
                tool.apply_components(&Compound::from([(
                    "minecraft:max_damage".into(),
                    Tag::Int(n),
                )]))
                .unwrap();
            }
            tool.set_damage(damage);
            let mut returned = None;
            Cutter(4).crafting_remainder(
                &host,
                &mut CraftingRemainderEvent {
                    stack: &tool,
                    remainder: &mut returned,
                },
            );
            let expected = after.map(|wear| {
                tool.set_damage(wear);
                tool
            });
            assert_eq!(returned, expected, "limit {limit:?}, initial wear {damage}");
        }
    }

    fn recipe() -> Crush {
        crate::test_world::register(|r| Crush {
            input: r.item_key(FLESH),
            output: r.item_key(AMADOU),
            stones: HAMMERSTONES.map(|id| r.item_key(id)),
        })
    }

    #[test]
    fn crushing_returns_one_worn_hammer_to_its_own_slot_until_it_breaks() {
        let recipe = recipe();
        for (slot, key) in [(0, recipe.stones[0]), (3, recipe.stones[1])] {
            let mut hammer = ItemStack::new(key, 3).unwrap();
            for use_number in 1..=16 {
                let mut cells = vec![None; 4];
                cells[slot] = Some(hammer.clone());
                cells[1] = Some(ItemStack::of(recipe.input));
                let grid = CraftingGrid::new(2, 2, cells).unwrap();
                assert!(recipe.matches(&1, grid.clone()));
                assert_eq!(
                    recipe.assemble(&1, grid.clone()),
                    Some(ItemStack::of(recipe.output))
                );
                let mut left = recipe.remaining_items(&1, grid).unwrap();
                if use_number < 16 {
                    hammer = left[slot].take().unwrap();
                    assert_eq!(hammer.item(), key);
                    assert_eq!(hammer.count(), 1);
                    assert_eq!(hammer.damage(), use_number);
                    let patch = hammer.components().unwrap().as_nbt();
                    assert_eq!(
                        patch.get(&"minecraft:max_damage".into()),
                        Some(&Tag::Int(16))
                    );
                    assert_eq!(
                        patch.get(&"minecraft:max_stack_size".into()),
                        Some(&Tag::Int(1))
                    );
                }
                assert_eq!(left, vec![None; 4]);
            }
        }
    }

    #[test]
    fn invalid_crushing_grids_neither_produce_output_nor_claim_a_tool() {
        let r = recipe();
        let [a, b] = r.stones;
        for items in [
            vec![a],
            vec![r.input, r.input],
            vec![a, b],
            vec![a, r.output],
            vec![r.output, b],
            vec![r.input, a, b],
            vec![r.input, r.output],
            vec![r.output, r.input],
        ] {
            let mut cells = items
                .into_iter()
                .map(|k| Some(ItemStack::of(k)))
                .collect::<Vec<_>>();
            cells.resize(4, None);
            let grid = CraftingGrid::new(2, 2, cells).unwrap();
            assert!(!r.matches(&1, grid.clone()));
            assert_eq!(r.assemble(&1, grid.clone()), None);
            assert_eq!(r.remaining_items(&1, grid), None);
        }
    }
}
