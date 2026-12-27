//! An index over gameplay rules. No hidden recipes are injected into the world.
use crate::{forage, hearth, knapping, rubble::HAMMERSTONES, tinder, tools};

use std::sync::OnceLock;

pub const CHAPTERS: &[(&str, &str)] = &[
    (
        "stone",
        "flint basalt_chunk quartzite_pebble obsidian_shard limestone_chunk sandstone_chunk pyrite flint_flake basalt_flake obsidian_flake limestone_flake flint_blade obsidian_blade flint_spearhead obsidian_spearhead flint_axe_head basalt_axe_head obsidian_axe_head",
    ),
    (
        "tools",
        "plant_fiber fiber_cord stick flint_knife obsidian_knife flint_spear obsidian_spear flint_crude_axe basalt_crude_axe obsidian_crude_axe digging_stick hardened_digging_stick",
    ),
    (
        "fire",
        "firewood firewood_bundle hearth fireboard fire_bow tinder_nest cattail_head cattail_fluff tinder_fungus fungus_flesh amadou punkwood birch_bark wood_ash",
    ),
    (
        "wild",
        "blackberry wild_strawberry lingonberry cranberry wild_fig prickly_pear cattail_rhizome wild_yam wild_taro river_clam wood_mushroom wood_grub hazelnut pine_cone",
    ),
    (
        "food",
        "roasting_spit griddle roasted_cattail_rhizome roasted_wild_yam roasted_wild_taro roasted_clam clam_shell roasted_mushroom roasted_grub hazelnut_kernel roasted_hazelnut pine_nuts empty_pine_cone burnt_food",
    ),
    (
        "meat",
        "porkchop cooked_porkchop beef cooked_beef mutton cooked_mutton chicken cooked_chicken rabbit cooked_rabbit cod cooked_cod salmon cooked_salmon",
    ),
];
pub struct Entry {
    pub id: String,
    pub name: &'static str,
    pub chapter: usize,
}
pub fn entries() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        CHAPTERS
            .iter()
            .enumerate()
            .flat_map(|(chapter, (kind, names))| {
                names.split_whitespace().map(move |name| {
                    let ns = if *kind == "meat" || matches!(name, "stick" | "flint") {
                        "minecraft"
                    } else {
                        "civilization"
                    };
                    Entry {
                        id: format!("{ns}:{name}"),
                        name,
                        chapter,
                    }
                })
            })
            .collect()
    })
}
pub fn index(id: &str) -> Option<usize> {
    entries().iter().position(|e| e.id == id)
}
pub fn known(id: &str) -> bool {
    index(id).is_some()
}

pub struct Slot {
    pub ids: Vec<String>,
    pub count: u32,
}
impl Slot {
    pub fn has(&self, id: &str) -> bool {
        self.ids.iter().any(|s| s == id)
    }
    fn one(id: &str) -> Self {
        Self::choice(&[id])
    }
    fn choice(ids: &[&str]) -> Self {
        Self {
            ids: ids.iter().map(|s| s.to_string()).collect(),
            count: 1,
        }
    }
    fn stack(id: &str, count: u32) -> Self {
        Self {
            count,
            ..Self::one(id)
        }
    }
}
pub struct Method {
    pub inputs: Vec<Slot>,
    pub outputs: Vec<Slot>,
    pub action: &'static str,
    pub amount: u32,
}
impl Method {
    pub fn cooking(&self) -> bool {
        matches!(self.action, "ash" | "spit" | "plate")
    }
    pub fn hearth_demo(&self) -> bool {
        self.cooking() || self.action == "harden"
    }
    pub fn crafting(&self) -> bool {
        matches!(self.action, "craft" | "crush" | "cut" | "pack" | "unpack")
    }

    // (input group, count in this cell). Vanilla shapeless ingredients
    // occupy separate cells. Bundling requires an intact stack per slot.
    pub fn grid(&self) -> [Option<(usize, u32)>; 4] {
        let mut slots = [None; 4];
        let mut next = slots.iter_mut();
        for (i, input) in self.inputs.iter().enumerate() {
            let cells = if self.action == "pack" {
                1
            } else {
                input.count
            };
            for _ in 0..cells {
                *next.next().expect("recipe exceeds inventory grid") =
                    Some((i, input.count / cells));
            }
        }
        slots
    }
    pub fn related(&self, id: &str, uses: bool) -> bool {
        (if uses { &self.inputs } else { &self.outputs })
            .iter()
            .any(|slot| slot.has(id))
    }
}

pub fn methods() -> &'static [Method] {
    static INDEX: OnceLock<Vec<Method>> = OnceLock::new();
    INDEX.get_or_init(build)
}

fn build() -> Vec<Method> {
    let mut pages = Vec::new();
    let mut add = |inputs, outputs, action, amount| {
        pages.push(Method {
            inputs,
            outputs,
            action,
            amount,
        })
    };
    let one = Slot::one;
    let choice = Slot::choice;
    let hearth = || one("civilization:hearth");
    let cutters = || choice(&[tools::FLAKE_IDS, tools::KNIFE_IDS].concat());
    knapping::journal(|raw, result, n| {
        add(
            vec![one(raw), choice(&HAMMERSTONES)],
            vec![one(result)],
            "hits",
            n,
        )
    });
    hearth::cooking::journal(|raw, result, tool, action, n| {
        let mut inputs = vec![one(raw), hearth()];
        if let Some(tool) = tool {
            inputs.push(one(tool))
        }
        let mut outputs = vec![one(result)];
        if raw == "civilization:pine_cone" {
            outputs.push(one(hearth::cooking::CONE))
        }
        add(inputs, outputs, action, n)
    });
    for (input, output) in tinder::processing::CRUSHING {
        add(
            vec![one(input), choice(&HAMMERSTONES)],
            vec![one(output)],
            "crush",
            0,
        )
    }
    let bundle = || one("civilization:firewood_bundle");
    let batch = || Slot::stack("civilization:firewood", hearth::bundling::STACK);
    add(
        vec![
            choice(&[tools::FIBER_CORD_ID, "civilization:firewood_bundle"]),
            batch(),
        ],
        vec![bundle()],
        "pack",
        hearth::bundling::MAX.into(),
    );
    add(vec![bundle()], vec![batch()], "unpack", 0);
    add(
        vec![one(forage::STICK), hearth()],
        vec![one(forage::HARD)],
        "harden",
        0,
    );
    for &(result, count, ingredients) in CRAFTING {
        let mut inputs: Vec<Slot> = vec![];
        let mut action = "craft";
        for &id in ingredients {
            if id == "#civilization:cutting_tools" {
                inputs.push(cutters());
                action = "cut"
            } else if let Some(slot) = inputs.iter_mut().find(|s| s.has(id)) {
                slot.count += 1
            } else {
                inputs.push(one(id))
            }
        }
        add(inputs, vec![Slot::stack(result, count)], action, 0)
    }
    add(
        vec![cutters()],
        vec![one("civilization:plant_fiber")],
        "grass",
        0,
    );
    add(
        vec![one("civilization:firewood"), choice(tools::FLAKE_IDS)],
        vec![one("minecraft:stick")],
        "whittle",
        0,
    );
    add(
        vec![choice(tools::KNIFE_IDS)],
        vec![one("civilization:birch_bark")],
        "strip",
        0,
    );
    add(
        vec![choice(&[
            "civilization:basalt_crude_axe",
            "civilization:flint_crude_axe",
            "civilization:obsidian_crude_axe",
        ])],
        vec![Slot::stack("civilization:firewood", 4)],
        "split",
        0,
    );
    for root in ["cattail_rhizome", "wild_yam", "wild_taro", "river_clam"] {
        add(
            vec![choice(&[forage::STICK, forage::HARD])],
            vec![one(&format!("civilization:{root}"))],
            "dig",
            0,
        )
    }
    add(
        vec![one("civilization:roasted_clam")],
        vec![one("civilization:clam_shell")],
        "eat",
        0,
    );
    add(
        vec![hearth()],
        vec![one("civilization:wood_ash")],
        "cool",
        0,
    );
    // A lit hearth is a state of the existing block, not a crafted item.
    add(
        vec![
            one("civilization:pyrite"),
            one("minecraft:flint"),
            choice(&[tinder::PUNK, tinder::FLUFF, tinder::AMADOU]),
        ],
        vec![hearth()],
        "spark",
        0,
    );
    add(
        vec![
            one("civilization:fireboard"),
            one("civilization:fire_bow"),
            choice(&[tinder::FLUFF, "civilization:tinder_nest"]),
        ],
        vec![hearth()],
        "drill",
        0,
    );
    pages
}

// The native compiler stages src/ alone. The tests compare this index with every
// bundled shapeless recipe, including stack counts and the cutting tools tag.
const CRAFTING: &[(&str, u32, &[&str])] = &[
    (
        "civilization:basalt_crude_axe",
        1,
        &[
            "civilization:basalt_axe_head",
            "minecraft:stick",
            "civilization:fiber_cord",
        ],
    ),
    (
        "civilization:cattail_fluff",
        1,
        &["civilization:cattail_head"],
    ),
    (
        "civilization:digging_stick",
        1,
        &["minecraft:stick", "#civilization:cutting_tools"],
    ),
    (
        "civilization:fiber_cord",
        1,
        &["civilization:plant_fiber", "civilization:plant_fiber"],
    ),
    (
        "civilization:fire_bow",
        1,
        &[
            "minecraft:stick",
            "minecraft:stick",
            "civilization:fiber_cord",
        ],
    ),
    (
        "civilization:fireboard",
        1,
        &["civilization:firewood", "civilization:firewood"],
    ),
    (
        "civilization:flint_crude_axe",
        1,
        &[
            "civilization:flint_axe_head",
            "minecraft:stick",
            "civilization:fiber_cord",
        ],
    ),
    (
        "civilization:flint_knife",
        1,
        &[
            "civilization:flint_blade",
            "minecraft:stick",
            "civilization:fiber_cord",
        ],
    ),
    (
        "civilization:flint_spear",
        1,
        &[
            "civilization:flint_spearhead",
            "minecraft:stick",
            "civilization:fiber_cord",
        ],
    ),
    (
        "civilization:fungus_flesh",
        1,
        &["civilization:tinder_fungus", "#civilization:cutting_tools"],
    ),
    (
        "civilization:griddle",
        1,
        &[
            "civilization:basalt_chunk",
            "civilization:basalt_chunk",
            "civilization:basalt_chunk",
        ],
    ),
    (
        "civilization:hearth",
        1,
        &[
            "civilization:firewood",
            "civilization:firewood",
            "civilization:firewood",
            "civilization:firewood",
        ],
    ),
    (
        "civilization:obsidian_crude_axe",
        1,
        &[
            "civilization:obsidian_axe_head",
            "minecraft:stick",
            "civilization:fiber_cord",
        ],
    ),
    (
        "civilization:obsidian_knife",
        1,
        &[
            "civilization:obsidian_blade",
            "minecraft:stick",
            "civilization:fiber_cord",
        ],
    ),
    (
        "civilization:obsidian_spear",
        1,
        &[
            "civilization:obsidian_spearhead",
            "minecraft:stick",
            "civilization:fiber_cord",
        ],
    ),
    (
        "civilization:roasting_spit",
        2,
        &[
            "minecraft:stick",
            "minecraft:stick",
            "#civilization:cutting_tools",
        ],
    ),
    (
        "civilization:tinder_nest",
        1,
        &[
            "civilization:plant_fiber",
            "civilization:plant_fiber",
            "civilization:plant_fiber",
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::serde_json::{self, Value, json};
    use std::{collections::BTreeSet, fs};
    fn read(path: impl AsRef<std::path::Path>) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }
    #[test]
    fn index_covers_every_declared_item() {
        let mut items = vec![];
        crate::declare_items(&mut mod_api::ItemsEvent { items: &mut items });
        let declared = items
            .into_iter()
            .map(|item| item.id)
            .collect::<BTreeSet<_>>();
        let pages = entries()
            .iter()
            .filter(|entry| entry.id.starts_with("civilization:"))
            .map(|entry| entry.id.clone())
            .collect::<BTreeSet<_>>();
        assert_eq!(declared, pages);
    }

    #[test]
    fn every_item_and_link_has_a_page_in_both_languages() {
        let mut names = BTreeSet::new();
        for e in entries() {
            assert!(names.insert(e.id.as_str()), "duplicate {}", e.id)
        }
        for path in fs::read_dir("assets/civilization/items").unwrap() {
            let file = path.unwrap().path();
            if file.extension().is_some_and(|ext| ext == "json") {
                let id = format!(
                    "civilization:{}",
                    file.file_stem().unwrap().to_str().unwrap()
                );
                assert!(known(&id), "missing {id}");
            }
        }
        for lang in ["zh_cn", "en_us"] {
            let text = read(format!("assets/civilization/lang/{lang}.json"));
            let check = |key: &str| {
                assert!(
                    text[format!("journal.civilization.{key}")]
                        .as_str()
                        .is_some_and(|s| !s.is_empty()),
                    "{lang} missing {key}"
                )
            };
            for e in entries() {
                if e.id.starts_with("civilization:") {
                    assert!(
                        std::path::Path::new(&format!("assets/civilization/items/{}.json", e.name))
                            .is_file()
                    );
                }
                check(&format!("note.{}", e.name));
                if lang == "zh_cn" {
                    check(&format!("pinyin.{}", e.name));
                }
            }
            for lesson in ["knap", "drill"] {
                for step in 0..4 {
                    check(&format!("demo.{lesson}.{step}"));
                }
            }
            for m in methods() {
                check(m.action);
                check(&format!("do.{}", m.action));
                assert!(m.inputs.len() <= 3 && m.outputs.len() <= 2);
                for g in m.inputs.iter().chain(&m.outputs) {
                    assert!(g.count >= 1 && !g.ids.is_empty());
                    for id in &g.ids {
                        assert!(known(id), "broken link {id}")
                    }
                }
            }
        }
    }
    #[test]
    fn index_matches_packaged_recipes() {
        let mut found = 0;
        for path in fs::read_dir("data/civilization/recipe").unwrap() {
            let file = path.unwrap().path();
            if file.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let r = read(&file);
            if r["type"] != "minecraft:crafting_shapeless" {
                continue;
            }
            if file.file_stem().unwrap() == "unbundle_firewood" {
                assert_eq!(r["result"]["count"], hearth::bundling::STACK);
                continue;
            }
            let (_, count, ids) = CRAFTING
                .iter()
                .find(|(id, _, _)| *id == r["result"]["id"])
                .unwrap_or_else(|| panic!("missing {file:?}"));
            assert_eq!(
                r["result"]["count"].as_u64().unwrap_or(1),
                u64::from(*count)
            );
            assert_eq!(r["ingredients"], json!(ids));
            found += 1;
        }
        assert_eq!(found, CRAFTING.len());
        assert_eq!(
            read("data/civilization/tags/item/cutting_tools.json")["values"],
            json!([tools::FLAKE_IDS, tools::KNIFE_IDS].concat())
        );
    }
    #[test]
    fn all_special_methods_can_be_looked_up() {
        let count = |a: &[&str]| methods().iter().filter(|m| a.contains(&m.action)).count();
        assert_eq!(count(&["hits"]), 11);
        assert_eq!(count(&["crush", "cut", "pack", "unpack", "harden"]), 8);
        assert_eq!(
            methods()
                .iter()
                .filter(|m| m.cooking() && m.related("civilization:hearth", true))
                .count(),
            27
        );
        let cone = methods()
            .iter()
            .find(|m| m.related("civilization:pine_cone", true))
            .unwrap();
        assert!(
            cone.outputs[0].has("civilization:pine_nuts")
                && cone.outputs[1].has(hearth::cooking::CONE)
        );
        let axe = methods()
            .iter()
            .find(|m| m.related("civilization:flint_axe_head", false))
            .unwrap();
        assert_eq!(axe.amount, 4);
        assert_eq!(axe.inputs[1].ids, HAMMERSTONES);
    }
}
