use super::*;
use crate::test_world::{Pos, TestWorld};

impl TestWorld {
    pub fn hearth(&mut self, pos: Pos, wood: i32) {
        assert!((1..=8).contains(&wood) && self.hearths.insert(pos));
        self.host.level.block_entity(pos).data = Fire {
            wood,
            tinder: Tinder::Fluff,
            dimension: "minecraft:overworld".into(),
            ..Fire::default()
        }
        .save();
    }

    fn fire(&self, pos: Pos) -> Fire {
        assert!(self.hearths.contains(&pos));
        Fire::read(&self.host.level.block_entity_at(pos).unwrap().data)
    }

    pub fn stage(&self, pos: Pos) -> &'static str {
        self.fire(pos).stage()
    }

    pub fn advance_fire(data: &mut Compound, ticks: u32, rain: bool) {
        let mut fire = Fire::read(data);
        for _ in 0..ticks {
            fire.tick(rain);
        }
        *data = fire.save();
    }

    pub fn spark(&mut self, player: u128, pos: Pos) -> bool {
        let mut fire = self.fire(pos);
        let lit = fire.strike(if self.raining { 0 } else { 2 });
        self.host.level.block_entity(pos).data = fire.save();
        if lit {
            self.master(player, "civilization:pyrite", Some("spark"));
        }
        lit
    }

    pub fn ignite(&mut self, player: u128, pos: Pos) {
        for _ in 0..10 {
            if self.spark(player, pos) {
                return;
            }
        }
        panic!("hearth at {pos:?} did not light");
    }

    pub fn bank(&mut self, player: u128, pos: Pos) -> bool {
        let mut fire = self.fire(pos);
        if !fire.toggle_bank() {
            return false;
        }
        self.host.level.block_entity(pos).data = fire.save();
        if fire.banked {
            self.practice(player, "bank");
        }
        true
    }

    pub fn take_ash(&mut self, player: u128, pos: Pos) -> Option<u32> {
        if !self.hearths.contains(&pos) {
            return None;
        }
        let amount = self.fire(pos).take_ash()? as u32;
        self.give(player, self.free_slot(player).unwrap(), ASH, amount);
        self.hearths.remove(&pos);
        self.host.level.remove_block_entity(pos);
        self.practice(player, "cool");
        Some(amount)
    }

    // Use the real picking, cooking, consumption and collection rules. The
    // fixture supplies the hit point and an explicit inventory slot.
    pub fn cook(&mut self, player: u128, pos: Pos, station: usize, slot: i32, sneak: bool) -> bool {
        let mut fire = self.fire(pos);
        let held = self.slot(player, slot).cloned();
        let id = held
            .as_ref()
            .map(|s| s.item().id(&self.host))
            .unwrap_or_default();
        let double = id == "civilization:pine_cone" && self.roll() & 1 != 0;
        let Some(action) = fire.cook(
            |id| Some(self.key(id)),
            &id,
            cooking::point(station),
            sneak,
            double,
        ) else {
            return false;
        };
        self.host.level.block_entity(pos).data = fire.save();
        if action.consume > 0 {
            let bag = &mut self.host.players.get_mut(player).unwrap().slots;
            if let Some(rest) = bag.remove(&slot).unwrap().shrink(action.consume as u32) {
                bag.insert(slot, rest);
            }
            return true;
        }
        if let Some(stack) = action.pickup {
            if let Some(method) = action.cooked_by {
                self.master(player, &stack.item().id(&self.host), Some(method));
            }
            self.put(player, slot, stack);
            if action.empty_cone {
                self.give(player, self.free_slot(player).unwrap(), cooking::CONE, 1);
            }
            return true;
        }
        false
    }
}
