//! Shapeless recipes. The tool stays in its own grid cell with one point of wear.
use super::*;

struct Process {
    input: ItemKey,
    output: ItemKey,
    tools: Vec<(ItemKey, u32)>,
    hammer: bool,
}

pub(super) fn register(r: &mut dyn Registrar) {
    let blades: Vec<_> = crate::tools::FLAKE_IDS
        .iter()
        .chain(crate::tools::KNIFE_IDS)
        .map(|id| (r.item_key(id), crate::tools::tool_durability(id)))
        .collect();
    let stones = ["civilization:basalt_chunk", "minecraft:cobblestone"]
        .map(|id| (r.item_key(id), 16))
        .to_vec();
    for (input, output, tools, hammer) in [
        (
            "minecraft:stick",
            crate::forage::STICK,
            blades.clone(),
            false,
        ),
        (
            "civilization:hazelnut",
            "civilization:roasted_hazelnut",
            stones.clone(),
            true,
        ),
        (FUNGUS, FLESH, blades, false),
        (FLESH, AMADOU, stones, true),
    ] {
        let recipe = Process {
            input: r.item_key(input),
            output: r.item_key(output),
            tools,
            hammer,
        };
        r.register_crafting_recipe_serializer(output, recipe);
    }
}
impl Process {
    fn tool(&self, grid: &CraftingGrid) -> Option<(usize, u32)> {
        let mut found = false;
        let mut tool = None;
        for (i, s) in grid.cells.iter().enumerate() {
            let Some(s) = s else { continue };
            if s.item() == self.input && !found {
                found = true
            } else if tool.is_none() {
                let (_, life) = self.tools.iter().find(|(k, _)| *k == s.item())?;
                tool = Some((i, *life));
            } else {
                return None;
            }
        }
        if found { tool } else { None }
    }
}
impl CraftingRecipeKind for Process {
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
        self.tool(&grid).is_some()
    }
    fn assemble(&self, _: &u8, grid: CraftingGrid) -> Option<ItemStack> {
        self.tool(&grid)?;
        Some(ItemStack::of(self.output))
    }
    fn remaining_items(&self, _: &u8, grid: CraftingGrid) -> Option<Vec<Option<ItemStack>>> {
        let (i, life) = self.tool(&grid)?;
        let mut rem = vec![None; grid.cells.len()];
        let mut tool = grid.cells[i].clone()?;
        let damage = tool.damage().saturating_add(1);
        if damage < life {
            if self.hammer {
                // Only the stone used as a hammer becomes a single damageable tool.
                tool.set_count(1).ok()?;
                let Tag::Compound(patch) = Tag::compound([
                    ("minecraft:max_stack_size", Tag::Int(1)),
                    ("minecraft:max_damage", Tag::Int(life as i32)),
                ]) else {
                    unreachable!()
                };
                tool.apply_components(&patch).ok()?;
            }
            tool.set_damage(damage);
            rem[i] = Some(tool);
        }
        Some(rem)
    }
}
