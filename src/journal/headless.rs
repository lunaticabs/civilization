use super::*;
use crate::test_world::TestWorld;

// Retain the actual outgoing payloads until the simulated client receives
// them. A reconnect drops any undelivered updates before the login snapshot.
#[derive(Default)]
pub(crate) struct TestUpdates(BTreeMap<u128, Vec<Update>>);

impl TestWorld {
    fn record(&mut self, player: u128, event: Progress<'_>) {
        let stored = self.player_data.get_mut(&player).unwrap();
        if let Some(msg) = commit_update(stored.clone(), event, |data| {
            *stored = data;
            true
        }) {
            self.journal_updates.0.entry(player).or_default().push(msg);
        }
    }

    pub(super) fn take_updates(&mut self, player: u128) -> Vec<Update> {
        self.journal_updates.0.remove(&player).unwrap_or_default()
    }

    pub(super) fn login(&mut self, player: u128) {
        self.record(player, Progress::Login);
    }

    pub fn observe(&mut self, player: u128) {
        let ids = observations(
            &self.host,
            self.host.players.get(player).unwrap().slots.values(),
        );
        if !ids.is_empty() {
            self.record(player, Progress::Seen(ids));
        }
    }

    pub fn see_carcass(&mut self, player: u128) {
        self.record(player, Progress::Seen(vec!["civilization:carcass".into()]));
    }

    pub fn crafted(&mut self, player: u128, recipe: &str, stack: &ItemStack) {
        craft_evidence(recipe, &stack.item().id(&self.host), stack, |event| {
            self.record(player, event)
        });
    }

    pub fn master(&mut self, player: u128, id: &str, action: Option<&str>) {
        assert!(catalog::known(id), "missing journal entry for {id}");
        self.record(player, Progress::Made(id, action));
    }

    pub fn practice(&mut self, player: u128, technique: &str) {
        self.record(player, Progress::Practice(technique));
    }

    fn book(&self, player: u128) -> Book {
        prepare_update(&mut self.player_data[&player].clone(), Progress::Login)
            .expect("unreadable journal")
            .book()
            .unwrap()
    }

    pub fn rank(&self, player: u128, id: &str) -> u8 {
        self.book(player)
            .records
            .get(id)
            .copied()
            .unwrap_or_default()
    }

    pub fn practiced(&self, player: u128, technique: &str) -> bool {
        self.book(player).practice.contains(technique)
    }

    pub fn mastered(&self, player: u128, title: &str) -> bool {
        self.book(player)
            .guides()
            .iter()
            .any(|guide| guide.done && guide.skill.is_some_and(|skill| skill.title() == title))
    }
}
