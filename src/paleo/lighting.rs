//! A burning light keeps the same game-time deadline in an inventory, on the
//! ground or in an unloaded chunk. Quenching freezes only the unspent fuel.
use super::*;
use kit::UNTIL;
mod craft;
pub use craft::{COATINGS, STONES, WOOD};
mod placed;
pub use placed::{blocks, click, tick_player};

pub const TORCH: &str = "civilization:bundle_torch";
pub const LAMP: &str = "civilization:grease_lamp";
const FAT: &str = "civilization:animal_fat";
const LEFT: &str = "civilization:burn_left";
const COATED: &str = "civilization:coated";
const BUNDLE: i32 = 120 * 20;
const OIL: i32 = 1200 * 20;

pub fn register(r: &mut dyn Registrar) {
    craft::register(r);
    placed::register(r);
    for id in [TORCH, LAMP] {
        let key = r.item_key(id);
        r.item_part(key, Light);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Fuel {
    until: i64,
    left: i32,
    coated: bool,
}
impl Fuel {
    fn read(id: &str, data: Option<&Compound>) -> Self {
        let get = |k: &str| data?.get(&k.into());
        Self {
            until: match get(UNTIL) {
                Some(Tag::Long(t)) => *t,
                _ => 0,
            },
            left: match get(LEFT) {
                Some(Tag::Int(t)) => (*t).clamp(0, 2 * OIL),
                _ if id == TORCH => BUNDLE,
                _ => OIL,
            },
            coated: matches!(get(COATED), Some(Tag::Byte(1))),
        }
    }
    fn tags(self) -> [(&'static str, Tag); 3] {
        [
            (UNTIL, Tag::Long(self.until)),
            (LEFT, Tag::Int(self.left)),
            (COATED, Tag::Byte(self.coated as i8)),
        ]
    }
    fn write(self, s: &mut ItemStack) -> Option<()> {
        patch(s, self.tags())?;
        let lit = if self.until > 0 { 1.0_f32 } else { 0.0 };
        let model = Tag::compound([("floats", Tag::List(vec![Tag::Float(lit.to_bits())]))]);
        let Tag::Compound(patch) = Tag::compound([("minecraft:custom_model_data", model)]) else {
            return None;
        };
        s.apply_components(&patch).ok()
    }
    fn remaining(self, now: i64) -> i32 {
        if self.until > 0 {
            self.until.saturating_sub(now).clamp(0, i64::from(2 * OIL)) as i32
        } else {
            self.left
        }
    }
    fn quench(&mut self, now: i64) {
        self.left = self.remaining(now);
        self.until = 0;
    }
    fn ignite(&mut self, now: i64) -> bool {
        if self.until != 0 || self.left <= 0 {
            return false;
        }
        self.until = now + i64::from(self.left);
        true
    }
    fn refill(&mut self, now: i64) -> bool {
        let remaining = self.remaining(now);
        if remaining > OIL {
            return false;
        }
        let burning = self.until > now;
        self.left = remaining + OIL;
        self.until = if burning {
            now + i64::from(self.left)
        } else {
            0
        };
        true
    }
    fn coat(&mut self) -> bool {
        if self.coated || self.until > 0 || self.left <= 0 {
            return false;
        }
        self.coated = true;
        self.left += BUNDLE;
        true
    }
    fn status(self, now: i64) -> Text {
        let remaining = self.remaining(now);
        if remaining <= 0 {
            return tr("action.civilization.light.empty");
        }
        Text::translate(
            if self.until > 0 {
                "tooltip.civilization.brand"
            } else {
                "tooltip.civilization.light.unlit"
            },
            vec![number((remaining + 19) / 20)],
        )
    }
}
pub fn treated(s: &ItemStack) -> bool {
    matches!(
        data(s).and_then(|d| d.get(&COATED.into())),
        Some(Tag::Byte(1))
    )
}

fn wet(h: &dyn Host, p: PlayerRef, l: LevelRef) -> bool {
    p.entity().is_in_water(h) == Some(true)
        || p.entity()
            .block_position(h)
            .and_then(|pos| raining(h, l, pos))
            == Some(true)
}
struct Light;
#[mod_api::horizon_part]
impl ItemPart for Light {
    fn inventory_tick(&self, h: &mut dyn ServerHost, e: &mut InventoryTickEvent) {
        if kit::expires(e.stack).is_some_and(|t| t > 0) {
            let _ = burn(h, e);
        }
    }
}
fn burn(h: &mut dyn ServerHost, e: &InventoryTickEvent) -> Option<()> {
    let p = h.players().acting_player()?;
    let l = p.level(h)?;
    let now = l.game_time(h)?;
    let id = e.stack.item().id(h);
    let mut fuel = Fuel::read(&id, data(e.stack));
    let out = fuel.until <= now;
    let soaked = id == TORCH && (e.selected || e.slot == -106) && wet(h, p, l);
    if !out && !soaked {
        return None;
    }
    let rest = if out && id == TORCH {
        None
    } else {
        fuel.quench(now);
        let mut s = e.stack.clone();
        fuel.write(&mut s)?;
        Some(s)
    };
    p.set_inventory_slot(h, slot(e.slot)?, rest).ok()?;
    let _ = p.action_bar(
        h,
        tr(if out {
            "action.civilization.ember_out"
        } else {
            "action.civilization.light.wet"
        }),
    );
    Some(())
}
pub(super) fn tooltip(h: &dyn ClientHost, e: &mut ItemTooltipEvent) -> bool {
    let id = e.stack.item().id(h);
    if !matches!(id.as_str(), TORCH | LAMP) {
        return false;
    }
    let now = h
        .client_session()
        .client_level()
        .and_then(|l| l.game_time(h))
        .unwrap_or_default();
    let fuel = Fuel::read(&id, data(e.stack));
    if fuel.coated {
        e.lines
            .push((tr("tooltip.civilization.light.coated"), 0xffe6bc76));
    }
    e.lines.push((fuel.status(now), 0xffffad55));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_successful_coating_or_refill_can_increase_saved_fuel() {
        #[derive(Clone, Copy, Debug)]
        enum Step {
            Light,
            Quench,
            Add,
            Wait(i64),
            Reload,
        }
        use Step::*;
        let (host, [torch, lamp]) = crate::test_items([TORCH, LAMP]);
        for (id, key, unit) in [(TORCH, torch, 120 * 20), (LAMP, lamp, 1200 * 20)] {
            let steps = [Light, Quench, Add, Wait(1), Wait(i64::from(unit)), Reload];
            crate::test_sequences(&steps, 4, |steps| {
                let mut fuel = Fuel::read(id, None);
                let mut now = 100;
                assert_eq!(fuel.remaining(now), unit);
                for &step in steps {
                    let before = fuel.remaining(now);
                    let mut expected = before;
                    match step {
                        Light => {
                            fuel.ignite(now);
                        }
                        Quench => fuel.quench(now),
                        Add => {
                            let added = if id == TORCH {
                                fuel.coat()
                            } else {
                                fuel.refill(now)
                            };
                            if added {
                                expected += unit;
                            }
                        }
                        Wait(ticks) => {
                            if fuel.until > now {
                                expected = (before - ticks as i32).max(0);
                            }
                            now += ticks;
                        }
                        Reload => {
                            let mut stack = ItemStack::of(key);
                            fuel.write(&mut stack).unwrap();
                            let saved = stack.to_saved_nbt(&host).unwrap();
                            let loaded = ItemStack::from_saved_nbt(&host, &saved).unwrap();
                            let restored = Fuel::read(id, data(&loaded));
                            assert_eq!(restored, fuel, "{id} {steps:?}");
                            fuel = restored;
                        }
                    }
                    assert_eq!(fuel.remaining(now), expected, "{id} {steps:?} at {step:?}");
                    assert!((0..=2 * unit).contains(&expected), "{id} {steps:?}");
                }
            });
        }
    }

    #[test]
    fn swapping_or_relighting_does_not_restore_spent_fuel() {
        let mut torch = Fuel::read(TORCH, None);
        assert!(torch.ignite(50));
        assert!(!torch.ignite(80));
        assert!(!torch.coat());
        torch.quench(250);
        assert_eq!(torch.remaining(9999), BUNDLE - 200);
        assert!(torch.coat());
        assert!(!torch.coat());
        assert!(torch.ignite(10000));
        let data = torch
            .tags()
            .into_iter()
            .map(|(k, v)| (k.into(), v))
            .collect();
        let mut placed = Fuel::read(TORCH, Some(&data));
        assert_eq!(placed, torch);
        assert_eq!(placed.remaining(10500), 2 * BUNDLE - 700);
        placed.quench(20000);
        assert!(!placed.ignite(20000));
    }
    #[test]
    fn adding_oil_extends_only_a_still_burning_lamp() {
        let mut lamp = Fuel::read(LAMP, None);
        assert!(lamp.refill(100));
        assert_eq!(lamp.remaining(100), 2 * OIL);
        assert_eq!(lamp.until, 0);
        assert!(lamp.ignite(100));
        let end = lamp.until;
        for (now, accepted, lit) in [
            (end - i64::from(OIL) - 1, false, true),
            (end - i64::from(OIL), true, true),
            (end - 1, true, true),
            (end, true, false),
        ] {
            let mut topped = lamp;
            assert_eq!(topped.refill(now), accepted);
            let extra = if accepted { i64::from(OIL) } else { 0 };
            assert_eq!(topped.until, if lit { end + extra } else { 0 });
            assert_eq!(i64::from(topped.remaining(now)), end - now + extra);
        }
    }

    #[test]
    fn torch_status_rounds_up_the_last_second_and_quenching_clears_the_lit_model() {
        let (_, [key]) = crate::test_items([TORCH]);
        let mut torch = Fuel::read(TORCH, None);
        let mut stack = ItemStack::of(key);
        assert!(torch.ignite(123));
        let end = torch.until;
        for (ticks, seconds) in [(21, 2), (20, 1), (1, 1)] {
            assert_eq!(
                torch.status(end - ticks),
                Text::translate("tooltip.civilization.brand", vec![number(seconds)])
            );
        }
        assert_eq!(torch.status(end), tr("action.civilization.light.empty"));
        for lit in [true, false] {
            if !lit {
                torch.quench(end - 1);
                assert_eq!(
                    torch.status(end),
                    Text::translate("tooltip.civilization.light.unlit", vec![number(1)])
                );
            }
            torch.write(&mut stack).unwrap();
            let components = stack.components().unwrap().as_nbt();
            let model = Tag::compound([(
                "floats",
                Tag::List(vec![Tag::Float(f32::from(lit).to_bits())]),
            )]);
            assert_eq!(
                components.get(&"minecraft:custom_model_data".into()),
                Some(&model)
            );
        }
    }

    #[test]
    fn full_or_spent_lamps_do_not_create_fuel_or_flame() {
        let mut lamp = Fuel::read(LAMP, None);
        assert_eq!(lamp.until, 0);
        assert!(lamp.ignite(5));
        assert!(lamp.refill(45));
        assert_eq!(lamp.remaining(50), OIL * 2 - 45);
        assert!(!lamp.refill(55));
        assert!(lamp.refill(60000));
        assert_eq!(lamp.until, 0);
        assert_eq!(lamp.remaining(60000), OIL);
        assert!(lamp.ignite(60100));
    }
}
