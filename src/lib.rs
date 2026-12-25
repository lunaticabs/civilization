//! Civilization native mod for Horizon (Minecraft 26.3 in Rust).
mod forage;
mod hearth;
mod knapping;
mod outcrop;
mod rubble;
mod tinder;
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
    fn standalone_models(
        &self,
        _: &RegistrationContext,
        e: &mut mod_api::StandaloneModelsEvent<'_>,
    ) {
        e.models.push(hearth::bow::PULLING.into());
    }
    fn model_baking_completed(
        &self,
        h: &mut dyn mod_api::ClientHost,
        _: &mut mod_api::ModelBakingCompletedEvent,
    ) {
        hearth::bow::resolve_model(h);
    }

    fn register_model_loaders(
        &self,
        _: &RegistrationContext,
        event: &mut mod_api::RegisterModelLoadersEvent<'_>,
    ) {
        event.loaders.push(tinder::cap::LOADER.into());
        event.loaders.push(hearth::frame::LOADER.into());
    }

    fn bake_model_loader(
        &self,
        _: &RegistrationContext,
        event: &mut mod_api::BakeModelLoaderEvent<'_>,
    ) {
        if event.loader == tinder::cap::LOADER {
            tinder::cap::bake(event.quads);
        } else if event.loader == hearth::frame::LOADER {
            hearth::frame::bake(event.quads);
        }
    }

    fn screen_render_post(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenRenderPostEvent<'_>,
    ) {
        knapping::window::draw(host, event.draw);
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        knapping::window::click(host, event.button)
    }

    fn living_model_posed(
        &self,
        _: &dyn mod_api::LoopContext,
        e: &mut mod_api::LivingModelPosedEvent,
    ) {
        hearth::strike::pose(e);
    }

    fn render_first_person_body(
        &self,
        _: &dyn mod_api::ClientHost,
        e: &mut mod_api::RenderFirstPersonBodyEvent,
    ) {
        hearth::strike::body(e);
    }

    fn client_disconnecting(
        &self,
        _: &dyn mod_api::ClientHost,
        _: &mut mod_api::ClientDisconnectingEvent,
    ) {
        hearth::strike::clear();
    }

    fn render_hand(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::RenderHandEvent,
    ) -> Flow {
        hearth::strike::render(event)
    }

    fn render_frame_pre(
        &self,
        host: &mut dyn mod_api::ClientHost,
        _event: &mut mod_api::RenderFramePreEvent,
    ) {
        hearth::strike::frame(host);
        knapping::window::flush(host);
        hearth::remainder::frame(host);
    }

    fn server_stopped(&self, _host: &mut dyn ServerHost, _event: &mut mod_api::ServerStoppedEvent) {
        hearth::bundling::reset();
        hearth::strike::reset();
        hearth::bow::reset();
        knapping::reset_sessions();
    }

    fn blocks(&self, _context: &RegistrationContext, event: &mut BlocksEvent<'_>) {
        forage::blocks(event);
        hearth::blocks(event);
        tinder::blocks(event);
        rubble::declare_blocks(event);
        knapping::declare_blocks(event);
    }

    fn items(&self, _context: &RegistrationContext, event: &mut ItemsEvent<'_>) {
        rubble::declare_items(event);
        tools::declare_items(event);
        forage::items(event);
        hearth::items(event);
        tinder::items(event);
    }

    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        rubble::register(r);
        outcrop::register(r);
        knapping::register(r);
        tools::register(r);
        forage::register(r);
        hearth::register(r);
        tinder::register(r);
    }

    fn right_click_block(
        &self,
        mut host: HostSide<'_>,
        event: &mut RightClickBlockEvent<'_>,
    ) -> Flow {
        forage::prevent_planting(event);
        if let HostSide::Server(server) = host.reborrow()
            && (forage::click(server, event).is_some()
                || tinder::click(server, event).is_some()
                || hearth::bow::click(server, event).is_some()
                || hearth::click(server, event).is_some())
        {
            *event.use_block = mod_api::TriState::False;
            *event.use_item = mod_api::TriState::False;
            *event.cancellation_result = mod_api::InteractionResult::Success;
            return Flow::Cancel;
        }
        knapping::on_right_click_block(&mut host, event)
    }

    fn player_destroyed_block(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PlayerDestroyedBlockEvent,
    ) {
        knapping::on_player_destroyed_block(host, event);
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut mod_api::ServerTickEvent<'_>) {
        if matches!(event.phase, mod_api::ServerTickPhase::ServerTickEnd { .. }) {
            hearth::bundling::flush(host);
            hearth::strike::tick(host);
            hearth::bow::tick(host);
        }
    }

    fn screen_key_pressed_pre(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ScreenKeyPressedPreEvent<'_>,
    ) -> Flow {
        if !event.cancelled && !event.repeat && hearth::remainder::close_key(host, event.key) {
            Flow::Cancel
        } else {
            Flow::Continue
        }
    }

    fn screen_closing(&self, _: &dyn mod_api::ClientHost, _: &mut mod_api::ScreenClosingEvent<'_>) {
        hearth::remainder::reset();
    }

    fn register_range_select_item_model_property(
        &self,
        _: &RegistrationContext,
        event: &mut mod_api::RegisterRangeSelectItemModelPropertyEvent<'_>,
    ) {
        event.properties.push(hearth::bundling::GROUPS.into());
    }

    fn item_model_range_property(
        &self,
        _: &dyn mod_api::ClientHost,
        event: &mut mod_api::ItemModelRangePropertyEvent<'_>,
    ) {
        if event.property == hearth::bundling::GROUPS {
            event.value = f32::from(hearth::bundling::groups(event.stack));
        }
    }

    fn item_tooltip(
        &self,
        host: &dyn mod_api::ClientHost,
        event: &mut mod_api::ItemTooltipEvent<'_>,
    ) {
        hearth::bundling::tooltip(event);
        hearth::ember::tooltip(host, event);
    }

    fn container_click(
        &self,
        host: &mut dyn ServerHost,
        event: &mut mod_api::ContainerClickEvent<'_>,
    ) -> Flow {
        hearth::bundling::take(host, event)
    }

    fn prepare_item_craft(
        &self,
        host: &mut dyn ServerHost,
        event: &mut PrepareItemCraftEvent<'_>,
    ) -> Option<mod_api::ItemStack> {
        tools::on_prepare_item_craft(host, event)
    }

    fn break_block(&self, host: &mut dyn ServerHost, event: &mut BreakBlockEvent<'_>) -> Flow {
        if forage::spent_root(host, event) {
            return Flow::Cancel;
        }
        tools::on_break_block(host, event)
    }

    fn player_harvest_check(&self, host: HostSide<'_>, event: &mut PlayerHarvestCheckEvent) {
        tools::on_player_harvest_check(host, event);
    }

    fn data_pack_files(&self, _: &mut dyn ServerHost, event: &mut mod_api::DataPackFilesEvent<'_>) {
        forage::station_recipes(event);
    }

    fn modify_default_components(
        &self,
        _: &dyn mod_api::DataLoadContext,
        event: &mut mod_api::ModifyDefaultComponentsEvent<'_>,
    ) {
        forage::defaults(event);
        if let Some(size) = hearth::stack_limit(event.item) {
            event
                .components
                .insert("minecraft:max_stack_size".into(), size.into());
        }
    }

    fn living_drops(&self, h: &mut dyn ServerHost, e: &mut mod_api::LivingDropsEvent) -> Flow {
        forage::hunt(h, e);
        Flow::Continue
    }
    fn living_entity_use_item_finish(
        &self,
        h: HostSide,
        e: &mut mod_api::LivingEntityUseItemFinishEvent,
    ) {
        if let HostSide::Server(h) = h {
            let _ = forage::eaten(h, e);
        }
    }
    fn block_drops(&self, level: &dyn LevelHost, event: &mut BlockDropsEvent<'_>) -> Flow {
        tools::on_block_drops(level, event);
        forage::drops(level, event);
        Flow::Continue
    }
}
