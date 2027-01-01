//! A single piece of tinder carries its deadline through transfers and saves.
use super::*;

pub const SHORT_TICKS: i64 = 10 * 20;
const DATA: &str = "minecraft:custom_data";
const LIT: &str = "civilization:lit";
const EXPIRES: &str = "civilization:expires";

fn data(stack: &ItemStack) -> Option<&Compound> {
    match stack.components()?.as_nbt().get(&DATA.into())? {
        Tag::Compound(data) => Some(data),
        _ => None,
    }
}

pub fn kindle(source: &ItemStack, now: i64, tinder: &str) -> Option<(ItemStack, i64)> {
    let seconds = match tinder {
        PUNK => 60,
        AMADOU => 240,
        _ => return None,
    };
    Some((lit_stack(source, now + seconds * 20)?, seconds))
}
pub fn lit_stack(source: &ItemStack, end: i64) -> Option<ItemStack> {
    let mut stack = source.clone();
    stack.set_count(1).ok()?;
    let mut tags = data(source).cloned().unwrap_or_default();
    tags.insert(LIT.into(), Tag::Byte(1));
    tags.insert(EXPIRES.into(), Tag::Long(end));
    let Tag::Compound(patch) = Tag::compound([
        (DATA, Tag::Compound(tags)),
        ("minecraft:max_stack_size", Tag::Int(1)),
    ]) else {
        unreachable!()
    };
    stack.apply_components(&patch).ok()?;
    Some(stack)
}

pub fn deadline(stack: &ItemStack) -> Option<i64> {
    let k = KEYS.get()?;
    if !k.tinder.contains(&stack.item()) {
        return None;
    }
    read_deadline(data(stack)?)
}

fn read_deadline(tags: &Compound) -> Option<i64> {
    match (tags.get(&LIT.into()), tags.get(&EXPIRES.into())) {
        (Some(Tag::Byte(1)), Some(Tag::Long(end))) => Some(*end),
        _ => None,
    }
}

fn remaining(end: i64, now: i64) -> String {
    let seconds = (end.saturating_sub(now).max(0) as u64).div_ceil(20);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub(super) fn countdown(end: i64, now: i64) -> Text {
    Text::translate(
        "tooltip.civilization.ember",
        vec![Text::literal(remaining(end, now))],
    )
}

pub fn tooltip(h: &dyn ClientHost, e: &mut ItemTooltipEvent) {
    let Some(end) = deadline(e.stack) else { return };
    if let Some(now) = h
        .client_session()
        .client_level()
        .and_then(|l| l.game_time(h))
    {
        e.lines.push((countdown(end, now), 0xffffad55));
    }
}
pub fn wet(h: &dyn ServerHost, p: PlayerRef, l: LevelRef) -> bool {
    let entity = p.entity();
    entity.is_in_water(h) == Some(true)
        || !crate::paleo::rainwear(h, p)
            && entity.position(h).is_some_and(|pos| {
                crate::paleo::raining(h, l, pos.map(|v| v.floor() as i32)) == Some(true)
            })
}

#[test]
fn only_lit_tinder_with_a_deadline_counts_as_an_ember() {
    let mut tags = Compound::default();
    tags.insert(EXPIRES.into(), Tag::Long(4801));
    assert_eq!(read_deadline(&tags), None);
    tags.insert(LIT.into(), Tag::Byte(1));
    assert_eq!(read_deadline(&tags), Some(4801));
    assert_eq!(remaining(4801, 1), "4:00");
    assert_eq!(remaining(4801, 3601), "1:00");
    assert_eq!(remaining(4801, 3621), "0:59");
    assert_eq!(remaining(4801, 4800), "0:01");
    assert_eq!(remaining(4801, 4801), "0:00");
    assert_eq!(remaining(4801, 4999), "0:00");
}

pub fn register(r: &mut dyn Registrar) {
    for id in [FLUFF, NEST, PUNK, AMADOU] {
        let key = r.item_key(id);
        r.item_part(key, Ember);
    }
}

#[derive(Debug, PartialEq)]
enum Carry {
    Extinguish,
    Countdown,
    Unchanged,
}

fn carry(end: i64, now: i64, selected: bool, wet: impl FnOnce() -> bool) -> Carry {
    if now >= end || wet() {
        Carry::Extinguish
    } else if selected && (end - now) % 20 == 0 {
        Carry::Countdown
    } else {
        Carry::Unchanged
    }
}

struct Ember;
#[mod_api::horizon_part]
impl ItemPart for Ember {
    fn inventory_tick(&self, h: &mut dyn ServerHost, e: &mut InventoryTickEvent) {
        let Some(end) = deadline(e.stack) else { return };
        let Some(p) = h.players().acting_player() else {
            return;
        };
        let Some(l) = p.level(h) else { return };
        let Some(now) = l.game_time(h) else { return };
        match carry(end, now, e.selected, || wet(h, p, l)) {
            Carry::Extinguish => {
                let Some(slot) = crate::paleo::slot(e.slot) else {
                    return;
                };
                let _ = p.set_inventory_slot(h, slot, residue(e.stack));
                let _ = p.action_bar(h, tr("action.civilization.ember_out"));
            }
            Carry::Countdown => {
                let _ = p.action_bar(h, countdown(end, now));
            }
            Carry::Unchanged => {}
        }
    }
    fn on_entity_item_update(
        &self,
        h: &mut dyn ServerHost,
        e: &mut OnEntityItemUpdateEvent,
    ) -> Flow {
        if let Some(end) = deadline(e.stack)
            && let Some(l) = e.item.entity().level(h)
            && l.game_time(h).is_some_and(|now| now >= end)
            && let Some(ash) = residue(e.stack)
        {
            let _ = e.item.set_stack(h, ash);
        }
        Flow::Continue
    }
}

fn residue(stack: &ItemStack) -> Option<ItemStack> {
    let k = KEYS.get()?;
    k.tinder[..2]
        .contains(&stack.item())
        .then(|| ItemStack::of(k.ash))
}

#[test]
fn borrowing_fire_splits_off_one_piece_and_preserves_its_absolute_expiry_on_reload() {
    use crate::test_world::{ALICE, TestWorld};
    let mut w = TestWorld::new(1);
    w.join(ALICE);
    w.advance(43);
    for (slot, id, duration) in [(0, PUNK, 60), (1, AMADOU, 240)] {
        let mut source = ItemStack::new(w.key(id), 3).unwrap();
        let tags = Tag::compound([("owner", Tag::Int(17))]);
        source
            .apply_components(&Compound::from([(DATA.into(), tags)]))
            .unwrap();
        let (ember, seconds) = kindle(&source, w.now, id).unwrap();
        assert_eq!(seconds, duration);
        assert_eq!(source.count(), 3);
        assert_eq!(read_deadline(data(&source).unwrap()), None);
        w.put(ALICE, slot, ember);
    }
    assert!(kindle(&ItemStack::of(w.key(NEST)), w.now, NEST).is_none());
    w.advance(21);
    w.reload();
    let lang = crate::lang::tests::Language::load("en_us");
    for (slot, id, end, remaining) in [(0, PUNK, 1243, "0:59"), (1, AMADOU, 4843, "3:59")] {
        let stack = w.slot(ALICE, slot).unwrap();
        assert_eq!((stack.item(), stack.count()), (w.key(id), 1));
        let tags = data(stack).unwrap();
        assert_eq!(tags.get(&"owner".into()), Some(&Tag::Int(17)));
        assert_eq!(read_deadline(tags), Some(end));
        assert!(countdown(end, w.now).render(&lang).contains(remaining));
    }
}

#[test]
fn only_the_selected_ember_counts_down_but_all_embers_expire_or_get_wet() {
    for selected in [true, false] {
        let update = |now, wet| carry(243, now, selected, || wet);
        assert_eq!(
            update(223, false),
            if selected {
                Carry::Countdown
            } else {
                Carry::Unchanged
            }
        );
        assert_eq!(update(223, true), Carry::Extinguish);
        assert_eq!(update(242, false), Carry::Unchanged);
        assert_eq!(update(243, false), Carry::Extinguish);
        assert_eq!(update(244, false), Carry::Extinguish);
    }
}
