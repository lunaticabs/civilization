use super::*;
use crate::test_world::TestWorld;
use mod_api::prelude::ModStateHost;

impl TestWorld {
    pub fn kill(&mut self, player: u128, body: u32, kind: &str) {
        self.with_entity(body, |host, holder| {
            assert!(
                CONTENTS
                    .get_existing(host.attachments(), holder)
                    .unwrap()
                    .is_none()
            );
            let loot = loot_data(host, kind, &[]).unwrap();
            CONTENTS.set(host.attachments(), holder, loot).unwrap();
        });
        self.see_carcass(player);
        self.practice(player, "hunt");
    }

    pub fn butcher(&mut self, player: u128, body: u32) -> bool {
        self.see_carcass(player);
        let selected = self.host.players.get(player).unwrap().selected_slot as i32;
        let Some(hand) = [selected, -106].into_iter().find(|&slot| {
            self.slot(player, slot)
                .is_some_and(|s| can_cut(&self.host, s))
        }) else {
            return false;
        };
        let mut data = self.body_data(body);
        if slots(&self.host, &data).iter().all(Option::is_none) {
            return false;
        }
        if first_cut(&mut data) {
            self.with_entity(body, |host, holder| {
                CONTENTS.set(host.attachments(), holder, data).unwrap();
            });
            let blade = self
                .host
                .players
                .get_mut(player)
                .unwrap()
                .slots
                .get_mut(&hand)
                .unwrap();
            blade.set_damage(blade.damage() + 1);
        }
        self.practice(player, "butcher");
        self.views.insert((player, body));
        true
    }

    fn body_data(&mut self, body: u32) -> Compound {
        self.with_entity(body, |host, holder| {
            CONTENTS
                .get_existing(host.attachments(), holder)
                .unwrap()
                .unwrap()
        })
    }

    pub fn loot(&mut self, body: u32, slot: usize) -> Option<ItemStack> {
        let data = self.body_data(body);
        slots(&self.host, &data)[slot].take()
    }

    // FakeHost exposes ITEMS on containers but not ENTITY_ITEMS on players.
    // Present the player's 36 actual slots through that transactional handler.
    pub fn take_loot(
        &mut self,
        player: u128,
        body: u32,
        shown: &ItemStack,
        slot: usize,
        one: bool,
    ) -> bool {
        if !self.views.contains(&(player, body)) {
            return false;
        }
        let pos = [0, i32::MIN, 1];
        let bag = (0..36).map(|i| self.slot(player, i).cloned()).collect();
        self.host
            .level
            .block_entity(pos)
            .with_items(36)
            .items
            .as_mut()
            .unwrap()
            .slots = bag;
        let result = self.with_entity(body, |host, holder| {
            let claim = Claim::read(host, holder, slot as i32, 0, i32::from(one), shown)?;
            let inventory = host
                .level
                .level()
                .capability(host, &ITEMS, pos, None)
                .unwrap();
            claim.deliver(host, &*inventory).ok()
        });
        let after = self
            .host
            .level
            .remove_block_entity(pos)
            .unwrap()
            .items
            .unwrap()
            .slots;
        let slots = &mut self.host.players.get_mut(player).unwrap().slots;
        slots.retain(|i, _| !(0..36).contains(i));
        slots.extend(
            after
                .into_iter()
                .enumerate()
                .filter_map(|(i, s)| Some((i as i32, s?))),
        );
        if result.is_some() {
            self.observe(player);
        }
        result.is_some()
    }
}
