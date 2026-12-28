//! A projectile carries the actual tool, including damage and haft, across saves.
//! Land game leaves a persistent body for the player to butcher in place.
use super::*;
use crate::{journal, lang::tr, paleo, tools};
pub(crate) mod carcass;
mod spear;
pub const SPEARS: [&str; 2] = ["civilization:flint_spear", "civilization:obsidian_spear"];
const MARK: &str = "civilization.speared";
const HARPOON: &str = "civilization:bone_harpoon";
pub fn register(r: &mut dyn Registrar) {
    spear::register(r);
    carcass::register(r);
}
pub fn renderers(e: &mut RegisterEntityRenderersEvent) {
    spear::renderers(e);
    carcass::renderers(e);
}
fn cutting(id: &str) -> bool {
    tools::KNIFE_IDS.contains(&id) || tools::FLAKE_IDS.contains(&id)
}
pub fn small(id: &str) -> bool {
    matches!(
        id,
        "minecraft:rabbit"
            | "minecraft:chicken"
            | "minecraft:cod"
            | "minecraft:salmon"
            | "civilization:deer"
    )
}
pub(crate) fn fish(id: &str) -> bool {
    matches!(
        id,
        "minecraft:cod" | "minecraft:salmon" | "minecraft:tropical_fish" | "minecraft:pufferfish"
    )
}
fn meat(id: &str) -> Option<(&'static str, u32)> {
    Some(match id {
        "civilization:aurochs" | "minecraft:cow" | "minecraft:mooshroom" => ("minecraft:beef", 6),
        "civilization:wild_boar" | "minecraft:pig" => ("minecraft:porkchop", 5),
        "civilization:wild_sheep" | "minecraft:sheep" | "minecraft:goat" => ("minecraft:mutton", 3),
        "civilization:deer" => ("minecraft:beef", 3),
        "minecraft:chicken" => ("minecraft:chicken", 1),
        "minecraft:rabbit" => ("minecraft:rabbit", 1),
        "minecraft:cod" => ("minecraft:cod", 1),
        "minecraft:salmon" => ("minecraft:salmon", 1),
        "minecraft:polar_bear" | "civilization:brown_bear" => ("minecraft:beef", 4),
        _ if animal(id).is_some() => ("minecraft:porkchop", 2),
        _ => return None,
    })
}
fn products(id: &str) -> Vec<(&'static str, u32)> {
    let large = matches!(animal(id), Some(Boar | Ox | Bear));
    let predator = matches!(animal(id), Some(Wolf | Bear | Croc | Hyena | Cat))
        || id == "minecraft:polar_bear";
    let mut drops = vec![("bone", if large { 3 } else { 1 })];
    if id != "minecraft:chicken" {
        drops.push(("raw_hide", if large { 2 } else { 1 }));
    }
    if !matches!(id, "minecraft:chicken" | "minecraft:rabbit") {
        drops.push(("animal_fat", if predator || large { 3 } else { 1 }));
        drops.push(("sinew", if predator || large { 4 } else { 2 }));
    }
    if id == "civilization:deer" {
        drops.push(("antler", 2));
    }
    if predator {
        if animal(id) != Some(Croc) {
            drops.push(("thick_fur", if large { 2 } else { 1 }));
        }
        drops.extend([("fang", 2), ("claw", 2)]);
    }
    drops
}
pub fn drops(h: &mut dyn ServerHost, e: &mut LivingDropsEvent) {
    if meat(e.kind).is_none() {
        return;
    }
    let Some(victim) = h.entity(e.entity) else {
        return;
    };
    let player = h
        .entity(e.source.causing as u32)
        .and_then(|a| LivingRef::new(a).player(h));
    if !fish(e.kind) {
        if carcass::spawn(h, victim, e.kind, e.drops).is_some() {
            e.drops.clear();
            if let Some(p) = player {
                journal::observe_carcass(h, p);
                journal::practice(h, p, "hunt");
                let _ = p.action_bar(h, tr("action.civilization.carcass.knife"));
            }
        }
        return;
    }
    let weapon = player
        .and_then(|p| LivingRef::new(p.entity()).hand_item(h, Hand::Main))
        .map(|s| s.item().id(h))
        .unwrap_or_default();
    let thrown = victim
        .tags(h)
        .is_some_and(|v| v.iter().any(|tag| tag == MARK));
    if thrown
        || (e.source.direct == e.source.causing
            && (cutting(&weapon) || SPEARS.contains(&weapon.as_str()) || weapon == HARPOON))
    {
        if let Some(p) = player {
            journal::practice(h, p, "hunt");
        }
    } else {
        e.drops.retain(|d| {
            !crate::forage::MEATS.contains(
                &d.stack
                    .item()
                    .id(h)
                    .replace("minecraft:cooked_", "minecraft:")
                    .as_str(),
            )
        });
        if let Some(p) = player {
            let _ = p.action_bar(h, tr("action.civilization.hunt"));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn medium_and_heavy_game_always_supply_hafting_materials() {
        for p in POPULATIONS {
            assert!(meat(p.id).is_some());
            let parts = products(p.id);
            for name in ["sinew", "raw_hide", "animal_fat", "bone"] {
                assert!(parts.iter().any(|(s, n)| *s == name && *n > 0));
            }
        }
        assert!(products("civilization:deer").contains(&("antler", 2)));
        assert!(products("civilization:dire_wolf").contains(&("thick_fur", 1)));
        assert!(!small("civilization:aurochs"));
    }
}
