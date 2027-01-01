use super::*;
use std::collections::{BTreeMap, BTreeSet};

fn declarations() -> BTreeMap<String, Item> {
    let mut list = Vec::new();
    items(&mut ItemsEvent { items: &mut list });
    list.into_iter()
        .map(|item| (item.id.clone(), item))
        .collect()
}

fn component<'a>(item: &'a Item, id: &str) -> Option<&'a Tag> {
    item.components
        .iter()
        .find(|(name, _)| name == id)?
        .1
        .as_ref()
}

#[test]
fn the_basket_item_places_its_own_block_without_a_second_automatic_item() {
    let mut list = Vec::new();
    blocks(&mut BlocksEvent { blocks: &mut list });
    let basket = list.iter().find(|block| block.id == BASKET).unwrap();
    let items = declarations();
    assert!(!basket.item);
    assert!(basket.properties.hardness.is_some_and(|v| v > 0. && v < 1.));
    assert_eq!(basket.properties.occludes, Some(false));
    assert_eq!(basket.properties.requires_tool, Some(false));
    assert_eq!(basket.properties.push_reaction, Some(PushReaction::Popped));
    assert_eq!(basket.block_item.as_deref(), Some(BASKET));
    assert_eq!(items[BASKET].block.as_deref(), Some(BASKET));
    assert_eq!(items[BASKET].max_stack_size, Some(1));
}

#[test]
fn hunting_equipment_wears_individually_and_materials_stack_without_damage() {
    let items = declarations();
    for (name, durability) in [
        ("bone_needle", 24),
        ("primitive_fishing_rod", 32),
        ("atlatl", 64),
    ] {
        let item = &items[&format!("civilization:{name}")];
        assert_eq!(item.max_stack_size, Some(1), "{name}");
        assert_eq!(
            component(item, "minecraft:max_damage"),
            Some(&Tag::Int(durability)),
            "{name}"
        );
        assert_eq!(
            component(item, "minecraft:damage"),
            Some(&Tag::Int(0)),
            "{name}"
        );
    }
    for (name, count) in [
        ("sinew", 16),
        ("bone", 16),
        ("spear_bag", 1),
        ("bundle_torch", 1),
    ] {
        let item = &items[&format!("civilization:{name}")];
        assert_eq!(item.max_stack_size, Some(count), "{name}");
        assert_eq!(component(item, "minecraft:max_damage"), None, "{name}");
        assert_eq!(component(item, "minecraft:damage"), None, "{name}");
    }
}

#[test]
fn garments_apply_armor_only_in_the_slot_their_template_equips() {
    let items = declarations();

    for (name, piece, slot, durability, armor) in [
        ("grass_cloak", "chestplate", "chest", 24, 0_f64),
        ("bark_poncho", "chestplate", "chest", 42, 0.),
        ("hide_bracers", "boots", "feet", 58, 1.),
        ("hide_leggings", "leggings", "legs", 70, 1.),
        ("hide_robe", "chestplate", "chest", 80, 2.),
        ("fur_coat", "chestplate", "chest", 96, 2.),
    ] {
        let item = &items[&format!("civilization:{name}")];
        assert_eq!(
            item.template,
            format!("minecraft:leather_{piece}"),
            "{name}"
        );
        assert_eq!(item.max_stack_size, Some(1), "{name}");
        assert_eq!(
            component(item, "minecraft:max_damage"),
            Some(&Tag::Int(durability)),
            "{name}"
        );
        let Some(Tag::List(modifiers)) = component(item, "minecraft:attribute_modifiers") else {
            panic!("missing armor attributes on {name}");
        };
        let [Tag::Compound(modifier)] = modifiers.as_slice() else {
            panic!("expected a single armor modifier on {name}");
        };
        assert_eq!(
            modifier[&"type".into()],
            Tag::String("minecraft:armor".into()),
            "{name}"
        );
        assert_eq!(modifier[&"slot".into()], Tag::String(slot.into()), "{name}");
        assert_eq!(
            modifier[&"amount".into()],
            Tag::Double(armor.to_bits()),
            "{name}"
        );
    }
}

#[test]
fn chest_garments_have_distinct_dyes_and_the_hide_pair_matches() {
    let items = declarations();
    let mut palette = BTreeSet::new();
    for id in [
        "grass_cloak",
        "bark_poncho",
        "hide_robe",
        "fur_coat",
        "hide_bracers",
    ] {
        let item = &items[&format!("civilization:{id}")];
        let Some(Tag::Int(color)) = component(item, "minecraft:dyed_color") else {
            panic!("missing dye on {id}")
        };
        assert!(palette.insert(*color), "indistinguishable garment {id}");
    }
    // Bracers and leggings form one matching pair. The four chest pieces
    // must remain distinguishable even with the same leather template.
    assert_eq!(
        component(&items["civilization:hide_bracers"], "minecraft:dyed_color"),
        component(&items["civilization:hide_leggings"], "minecraft:dyed_color")
    );
}

#[test]
fn inventory_writes_distinguish_armor_offhand_and_regular_slots() {
    for (source, dest) in (0..36).map(|i| (i, i as u32)).chain([
        (100, 36),
        (101, 37),
        (102, 38),
        (103, 39),
        (-106, 40),
    ]) {
        assert_eq!(slot(source), Some(dest), "slot {source}");
    }
    for invalid in [-107, -105, -1, 36, 39, 40, 99, 104] {
        assert_eq!(slot(invalid), None, "slot {invalid}");
    }
}

#[test]
fn continuous_rain_at_midnight_chills_an_unprotected_player_after_fourteen_seconds() {
    use crate::test_world::{ALICE, CAMP, TestWorld};
    let mut w = TestWorld::new(1);
    w.join(ALICE);
    w.advance(18000);
    w.raining = true;
    let mut reading = (0, false);
    for tick in 1..=280 {
        w.advance(1);
        if environment_due(w.now) {
            reading = w.temperature(ALICE, CAMP, false, reading.0);
        }
        assert_eq!(reading.1, tick == 280, "tick {tick}");
    }
}
