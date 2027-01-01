//! Wild foods and their processing. Saturation is the total restored, in food points.
mod habitat;
use crate::tools::{FLAKE_IDS, KNIFE_IDS};
use mod_api::*;
use std::{collections::HashMap, sync::OnceLock};

pub const STICK: &str = "civilization:digging_stick";
pub const HARD: &str = "civilization:hardened_digging_stick";
pub(crate) const FOODS: &[(&str, i32, f32)] = &[
    ("blackberry", 2, 0.6),
    ("wild_strawberry", 2, 0.6),
    ("lingonberry", 2, 0.8),
    ("cranberry", 2, 0.6),
    ("wild_fig", 3, 0.8),
    ("prickly_pear", 3, 1.0),
    ("cattail_rhizome", 1, 0.2),
    ("roasted_cattail_rhizome", 5, 4.0),
    ("wild_yam", 1, 0.2),
    ("roasted_wild_yam", 6, 5.0),
    ("wild_taro", 1, 0.2),
    ("roasted_wild_taro", 6, 5.5),
    ("river_clam", 0, 0.),
    ("roasted_clam", 4, 4.8),
    ("wood_mushroom", 2, 0.8),
    ("roasted_mushroom", 4, 3.2),
    ("wood_grub", 1, 0.4),
    ("roasted_grub", 3, 3.0),
    ("hazelnut", 0, 0.),
    ("hazelnut_kernel", 3, 3.2),
    ("roasted_hazelnut", 4, 4.2),
    ("pine_cone", 0, 0.),
    ("pine_nuts", 4, 4.5),
];
pub(crate) const MEATS: &[&str] = &[
    "minecraft:porkchop",
    "minecraft:beef",
    "minecraft:mutton",
    "minecraft:chicken",
    "minecraft:rabbit",
    "minecraft:cod",
    "minecraft:salmon",
];
static KEYS: OnceLock<HashMap<String, ItemKey>> = OnceLock::new();
fn key(id: &str) -> Option<ItemKey> {
    KEYS.get()?.get(id).copied()
}
fn resolve_keys(r: &mut dyn Registrar) -> HashMap<String, ItemKey> {
    let mut keys = HashMap::new();
    for &(name, _, _) in FOODS {
        keys.insert(name.into(), r.item_key(&format!("civilization:{name}")));
    }
    keys.insert("bitumen".into(), r.item_key("civilization:bitumen"));
    for &raw in MEATS {
        let cooked = raw.replace("minecraft:", "minecraft:cooked_");
        keys.insert(raw.into(), r.item_key(raw));
        keys.insert(cooked.clone(), r.item_key(&cooked));
    }
    for &id in FLAKE_IDS.iter().chain(KNIFE_IDS).chain(&[
        STICK,
        HARD,
        "civilization:clam_shell",
        "civilization:cattail_head",
        "minecraft:apple",
        "minecraft:wheat_seeds",
        "minecraft:melon_slice",
        "minecraft:sweet_berries",
        "civilization:punkwood",
    ]) {
        keys.insert(id.into(), r.item_key(id));
    }
    keys
}
pub fn register(r: &mut dyn Registrar) {
    let _ = KEYS.set(resolve_keys(r));
    r.register_crafting_recipe_serializer("civilization:disabled_cooking_station", DisabledStation);
    habitat::register(r);
}
// A workbench can take the original recipe even when prepare_item_craft
// replaces its preview. Replace the recipes at data load for both grid sizes.
pub fn station_recipes(e: &mut DataPackFilesEvent) {
    for name in [
        "furnace",
        "smoker",
        "campfire",
        "soul_campfire",
        "torch",
        "soul_torch",
        "fishing_rod",
    ]
    .into_iter()
    .chain(crate::tools::DISABLED_WOODEN_TOOL_RECIPES.iter().copied())
    {
        e.files.push((
            format!("recipe/minecraft:{name}"),
            br#"{"type":"civilization:disabled_cooking_station"}"#.to_vec(),
        ));
    }
    e.files.push((
        "loot_table/minecraft:gameplay/fishing/treasure".into(),
        br#"{"type":"minecraft:fishing","pools":[]}"#.to_vec(),
    ));
}
struct DisabledStation;
impl CraftingRecipeKind for DisabledStation {
    type Value = u8;
    fn codec(&self) -> Option<CraftingRecipeCodec<u8>> {
        Some(CraftingRecipeCodec::wire())
    }
    fn decode(&self, _: &str) -> Result<u8, String> {
        Ok(0)
    }
    fn write(&self, _: &u8) -> Result<String, String> {
        Ok("{}".into())
    }
    fn matches(&self, _: &u8, _: CraftingGrid) -> bool {
        false
    }
    fn assemble(&self, _: &u8, _: CraftingGrid) -> Option<ItemStack> {
        None
    }
}
pub fn items(e: &mut ItemsEvent) {
    for &(name, n, sat) in FOODS {
        let mut item = Item::new(
            format!("civilization:{name}"),
            if n == 0 {
                "minecraft:flint"
            } else {
                "minecraft:apple"
            },
        );
        item.max_stack_size = Some(16);
        if n > 0 {
            item.components.push((
                "minecraft:food".into(),
                Some(Tag::compound([
                    ("nutrition", Tag::Int(n)),
                    ("saturation", Tag::Float(sat.to_bits())),
                ])),
            ));
        }
        e.items.push(item);
    }
    let mut shell = Item::new("civilization:clam_shell", "minecraft:flint");
    shell.max_stack_size = Some(32);
    e.items.push(shell);
}
pub fn defaults(e: &mut ModifyDefaultComponentsEvent) {
    if MEATS.contains(&e.item)
        && let Some(food) = e.components.get_mut("minecraft:food")
    {
        food["nutrition"] = 1.into();
        food["saturation"] = 0.2.into();
    }
}
pub fn eaten(h: &mut dyn ServerHost, e: &LivingEntityUseItemFinishEvent) -> Option<()> {
    let (p, id) = survival_meal(h, e)?;
    let l = p.level(h)?;
    if id == "civilization:roasted_clam" {
        let shell = ItemStack::of(key("civilization:clam_shell")?);
        crate::journal::practice(h, p, "eat");
        if p.give_stack(h, shell.clone()).is_err() {
            let _ = LivingRef::new(p.entity()).drop(h, shell, false, false);
        }
        return Some(());
    }
    let (effect, duration) = food_effect(&id, || l.with_random(h, |rng| rng.next_int()))?;
    let id = h.effect_key(effect)?;
    LivingRef::new(p.entity())
        .add_effect(h, &ActiveEffect::new(id, duration, 0, false, true, true));
    Some(())
}

fn survival_meal(
    h: &mut dyn ServerHost,
    e: &LivingEntityUseItemFinishEvent,
) -> Option<(PlayerRef, String)> {
    let p = h.players().acting_player()?;
    if e.entity.is_some() || p.is_creative(h)? {
        return None;
    }
    Some((p, e.stack.item().id(h)))
}

fn food_effect(id: &str, roll: impl FnOnce() -> Option<i32>) -> Option<(&'static str, i32)> {
    match id {
        "civilization:wild_yam" | "civilization:wild_taro" | "civilization:cattail_rhizome" => {
            Some(("minecraft:nausea", 160))
        }
        "civilization:wood_grub" => Some(("minecraft:nausea", 100)),
        raw if MEATS.contains(&raw) && roll()? & 3 != 0 => Some(("minecraft:hunger", 400)),
        _ => None,
    }
}

pub(crate) fn cooked(id: &str) -> Option<&'static str> {
    match id {
        STICK => Some(HARD),
        "civilization:cattail_rhizome" => Some("civilization:roasted_cattail_rhizome"),
        "civilization:wild_yam" => Some("civilization:roasted_wild_yam"),
        "civilization:wild_taro" => Some("civilization:roasted_wild_taro"),
        "civilization:river_clam" => Some("civilization:roasted_clam"),
        "civilization:wood_mushroom" => Some("civilization:roasted_mushroom"),
        "civilization:wood_grub" => Some("civilization:roasted_grub"),
        "civilization:hazelnut" => Some("civilization:roasted_hazelnut"),
        "civilization:pine_cone" => Some("civilization:pine_nuts"),
        _ => None,
    }
}
pub(crate) fn raw_key(id: &str) -> Option<ItemKey> {
    key(id.strip_prefix("civilization:").unwrap_or(id))
}
pub(crate) fn harden(h: &dyn Host, stack: &ItemStack) -> Option<ItemStack> {
    let mut result = crate::paleo::stack(h, HARD, 1)?;
    result.set_damage(stack.damage().min(23) * 2);
    Some(result)
}
fn blade(id: &str) -> bool {
    FLAKE_IDS.contains(&id) || KNIFE_IDS.contains(&id)
}
pub use habitat::{blocks, click, drops, prevent_planting, spent_root};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_roast_is_edible_and_cannot_be_roasted_again() {
        let mut count = 0;
        for &(name, n, _) in FOODS {
            let result = cooked(&format!("civilization:{name}"));
            if n == 0 {
                assert!(result.is_some());
            }
            if let Some(output) = result {
                count += 1;
                assert!(
                    FOODS
                        .iter()
                        .any(|f| Some(f.0) == output.strip_prefix("civilization:") && f.1 > n)
                );
                assert!(cooked(output).is_none());
            }
        }
        assert_eq!(count, 8);
        assert_eq!(cooked(STICK), Some(HARD));
        assert_eq!(crate::tools::tool_durability(STICK), 24);
        assert_eq!(crate::tools::tool_durability(HARD), 48);
    }
    #[test]
    fn stacks_and_raw_food() {
        let mut declared = vec![];
        items(&mut ItemsEvent {
            items: &mut declared,
        });
        assert_eq!(declared.len(), 24);
        assert_eq!(declared.last().unwrap().max_stack_size, Some(32));
        for (item, &(id, _, _)) in declared.iter().zip(FOODS) {
            let raw = matches!(id, "pine_cone" | "hazelnut" | "river_clam");
            assert_eq!(
                item.template,
                if raw {
                    "minecraft:flint"
                } else {
                    "minecraft:apple"
                },
                "{id}"
            );
            assert_eq!(item.max_stack_size, Some(16));
            assert_eq!(
                item.components.iter().any(|(k, _)| k == "minecraft:food"),
                !raw
            );
        }
    }

    #[test]
    fn disabled_stations_round_trip_as_unmatchable_recipes() {
        let (_, [plank]) = crate::test_items(["minecraft:oak_planks"]);
        let rule = DisabledStation;
        assert!(rule.codec().is_some());
        let value = rule.decode("{}").unwrap();
        let data = rule.write(&value).unwrap();
        assert!(
            serde_json::from_str::<serde_json::Value>(&data)
                .unwrap()
                .is_object()
        );
        let loaded = rule.decode(&data).unwrap();
        for n in [2, 3] {
            let grid = CraftingGrid::new(n, n, vec![Some(ItemStack::of(plank)); (n * n) as usize])
                .unwrap();
            assert!(!rule.matches(&loaded, grid.clone()));
            assert!(rule.assemble(&loaded, grid).is_none());
        }
    }

    #[test]
    fn cooked_food_is_safe_and_only_raw_meat_rolls_for_hunger() {
        let fixed = |id: &str| food_effect(id, || panic!("unexpected hunger roll for {id}"));
        for id in ["wild_yam", "wild_taro", "cattail_rhizome"] {
            assert_eq!(
                fixed(&format!("civilization:{id}")),
                Some(("minecraft:nausea", 160))
            );
        }
        assert_eq!(
            fixed("civilization:wood_grub"),
            Some(("minecraft:nausea", 100))
        );
        for &(name, _, _) in FOODS {
            if let Some(result) = cooked(&format!("civilization:{name}")) {
                assert_eq!(fixed(result), None, "{result}");
            }
        }
        for raw in MEATS {
            let prepared = raw.replace("minecraft:", "minecraft:cooked_");
            assert_eq!(fixed(&prepared), None);
            for roll in -8i32..=7 {
                let expected = (roll % 4 != 0).then_some(("minecraft:hunger", 400));
                assert_eq!(food_effect(raw, || Some(roll)), expected, "{raw} {roll}");
            }
        }
    }

    #[test]
    fn hardening_keeps_the_fraction_of_durability_already_used() {
        let (host, [wood, charred]) = crate::test_items([STICK, HARD]);
        for (wear, after) in [(0, 0), (1, 2), (12, 24), (23, 46), (24, 46)] {
            let mut s = ItemStack::of(wood);
            s.set_damage(wear);
            let cooked = harden(&host, &s).unwrap();
            assert_eq!((cooked.item(), cooked.damage()), (charred, after));
        }
    }

    #[test]
    fn harvesting_blades_include_flakes_and_knives_but_not_axe_heads_or_tools() {
        for id in [
            "flint_knife",
            "obsidian_knife",
            "basalt_flake",
            "limestone_flake",
        ] {
            assert!(blade(&format!("civilization:{id}")));
        }
        for id in [
            "civilization:flint_axe_head",
            "civilization:flint_crude_axe",
            "minecraft:iron_sword",
            STICK,
        ] {
            assert!(!blade(id));
        }
    }

    #[test]
    fn only_a_survival_players_own_meal_can_grant_food_effects_or_a_shell() {
        let (mut h, [clam]) = crate::test_items(["civilization:roasted_clam"]);
        h.join(1, 1);
        h.players.acting = Some(1);
        for (entity, creative, eligible) in [
            (Some(40), false, false),
            (None, true, false),
            (None, false, true),
        ] {
            h.players.get_mut(1).unwrap().creative = creative;
            let event = LivingEntityUseItemFinishEvent {
                stack: &ItemStack::of(clam),
                entity,
                hand: Hand::Main,
                duration: 32,
                result: &mut None,
            };
            let target = survival_meal(&mut h, &event).map(|(p, item)| (p.uuid(), item));
            assert_eq!(
                target,
                eligible.then(|| (1, "civilization:roasted_clam".to_owned()))
            );
        }
    }
}
