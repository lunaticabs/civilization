//! Civilization native mod for Horizon (Minecraft 26.3 in Rust).
mod knapping;
mod outcrop;
mod rubble;
mod tools;

use mod_api::{
    self, BlockDropsEvent, BlocksEvent, BreakBlockEvent, Flow, Hooks, HostSide, ItemsEvent,
    LevelHost, PlayerDestroyedBlockEvent, PlayerHarvestCheckEvent, PrepareItemCraftEvent,
    Registrar, RegistrationContext, RightClickBlockEvent, ServerHost,
};

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn blocks(&self, _context: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        rubble::declare_blocks(event);
        knapping::declare_blocks(event);
    }

    fn items(&self, _context: &RegistrationContext, event: &mut ItemsEvent<'_>) {
        rubble::declare_items(event);
        tools::declare_items(event);
    }

    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        rubble::register(r);
        outcrop::register(r);
        knapping::register(r);
        tools::register(r);
    }

    fn right_click_block(&self, mut host: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
        knapping::on_right_click_block(&mut host, event)
    }

    fn player_destroyed_block(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerDestroyedBlockEvent,
    ) {
        knapping::on_player_destroyed_block(host, event);
    }

    fn prepare_item_craft(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PrepareItemCraftEvent<'_>,
    ) -> Option<mod_api::ItemStack> {
        tools::on_prepare_item_craft(host, event)
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        tools::on_break_block(host, event)
    }

    fn player_harvest_check(&self, host: HostSide<'_>, event: &mut PlayerHarvestCheckEvent) {
        tools::on_player_harvest_check(host, event);
    }

    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        tools::on_block_drops(level, event);
        Flow::Continue
    }
}
