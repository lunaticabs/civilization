//! Deterministic fixtures shared by the module and integration suites.
//! Keep game rules next to the production code that owns them.
use mod_api::{prelude::ItemsHost, testing::FakeHost, *};
use rand_chacha::{
    ChaCha8Rng,
    rand_core::{RngCore, SeedableRng},
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) type Pos = [i32; 3];
pub(crate) const ALICE: u128 = 1;
pub(crate) const BOB: u128 = (1 << 100) + 1;
pub(crate) const CAMP: Pos = [0, 69, -2];

/// Obtain keys from a fixture-local registrar. Keep all related requests
/// in one call: slots from separate registrars or FakeHost tables may differ.
pub(crate) fn register<T: Send + 'static>(build: fn(&mut dyn Registrar) -> T) -> T {
    use std::sync::{Arc, Mutex};
    struct Fixture<T>(fn(&mut dyn Registrar) -> T, Arc<Mutex<Option<T>>>);

    #[mod_api::horizon_part]
    impl<T: Send + 'static> Hooks for Fixture<T> {
        fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
            *self.1.lock().unwrap() = Some((self.0)(r));
        }
    }

    let result = Arc::new(Mutex::new(None));
    let entry = ModEntry::new("civilization", Box::new(Fixture(build, result.clone())));
    mod_api::testing::with_mods([entry].into(), || result.lock().unwrap().take().unwrap())
}

pub(crate) struct TestWorld {
    pub host: FakeHost,
    pub now: i64,
    pub raining: bool,
    pub player_data: BTreeMap<u128, Compound>,
    pub journal_updates: crate::journal::TestUpdates,
    pub hearths: BTreeSet<Pos>,
    entity_data: BTreeMap<u32, Compound>,
    pub views: BTreeSet<(u128, u32)>,
    rng: ChaCha8Rng,
}

impl TestWorld {
    pub fn new(seed: u64) -> Self {
        let mut host = FakeHost::new();
        let mut declarations = vec![];
        crate::declare_items(&mut ItemsEvent {
            items: &mut declarations,
        });
        let mut ids: BTreeSet<_> = crate::journal::catalog::entries()
            .iter()
            .filter(|entry| entry.id.starts_with("minecraft:"))
            .map(|entry| entry.id.clone())
            .collect();
        for item in declarations {
            assert!(ids.insert(item.id.clone()), "duplicate item {}", item.id);
            if let Some(size) = item.max_stack_size {
                host.registries.item_component(
                    &item.id,
                    "minecraft:max_stack_size",
                    Tag::Int(size as i32),
                );
            }
            for (name, value) in item.components {
                if let Some(value) = value {
                    host.registries.item_component(&item.id, &name, value);
                }
            }
        }
        for id in &ids {
            if let Some(size) = crate::hearth::stack_limit(id) {
                host.registries.item_component(
                    id,
                    "minecraft:max_stack_size",
                    Tag::Int(size as i32),
                );
            }
        }
        host.registries
            .resolve_items(ids.iter().map(|s| Identifier::parse(s).unwrap()))
            .unwrap();
        Self {
            host,
            now: 0,
            raining: false,
            player_data: BTreeMap::new(),
            journal_updates: Default::default(),
            hearths: BTreeSet::new(),
            entity_data: BTreeMap::new(),
            views: BTreeSet::new(),
            rng: ChaCha8Rng::seed_from_u64(seed),
        }
    }

    pub fn join(&mut self, player: u128) {
        assert!(
            !self.player_data.contains_key(&player),
            "player {player} already joined"
        );
        let entity = self.player_data.len() as u32 + 1;
        self.host.join(player, entity);
        self.player_data.entry(player).or_default();
    }

    pub fn key(&self, id: &str) -> ItemKey {
        self.host
            .item_key(&Identifier::parse(id).unwrap())
            .unwrap_or_else(|| panic!("unregistered {id}"))
    }

    pub fn slot(&self, player: u128, slot: i32) -> Option<&ItemStack> {
        self.host.players.get(player).unwrap().slots.get(&slot)
    }

    pub fn put(&mut self, player: u128, slot: i32, stack: ItemStack) {
        let limit = self.host.max_stack_size(stack.item()).unwrap();
        assert!(stack.count() <= limit, "{stack:?} exceeds {limit}");
        let slots = &mut self.host.players.get_mut(player).unwrap().slots;
        assert!(slots.insert(slot, stack).is_none(), "slot {slot} occupied");
    }

    pub fn give(&mut self, player: u128, slot: i32, id: &str, count: u32) {
        self.put(player, slot, ItemStack::new(self.key(id), count).unwrap());
    }

    pub fn count(&self, player: u128, id: &str) -> u32 {
        let key = self.key(id);
        self.host
            .players
            .get(player)
            .unwrap()
            .slots
            .values()
            .filter(|stack| stack.item() == key)
            .map(ItemStack::count)
            .sum()
    }

    pub fn roll(&mut self) -> u32 {
        self.rng.next_u32()
    }

    pub fn advance(&mut self, ticks: u32) {
        for &pos in &self.hearths {
            let block = self.host.level.block_entity(pos);
            Self::advance_fire(&mut block.data, ticks, self.raining);
        }
        self.now += i64::from(ticks);
    }

    // FakeHost answers every holder from a single attachment map. Select
    // just this entity's saved envelope for the entire transaction, including
    // any rollback, and let the SDK encode it before switching owners.
    pub fn with_entity<R>(&mut self, id: u32, act: impl FnOnce(&mut FakeHost, Holder) -> R) -> R {
        assert_eq!(self.host.journal.depth(), 0);
        let previous = std::mem::take(&mut self.host.attachments);
        if let Some(data) = self.entity_data.remove(&id) {
            self.host.attachments.read_saved_over(data);
        }
        let result = act(&mut self.host, Holder::Entity(id));
        assert_eq!(self.host.journal.depth(), 0);
        let saved = self.host.attachments.to_nbt();
        if !saved.is_empty() {
            self.entity_data.insert(id, saved);
        }
        self.host.attachments = previous;
        result
    }

    // Cross the NBT boundary, rebuilding the host without transient inventory
    // handles. The fixture clock and RNG resume at the same instant.
    pub fn reload(&mut self) {
        assert_eq!(
            self.host.journal.depth(),
            0,
            "cannot save an open transaction"
        );
        let mut next = Self::new(0);
        next.now = self.now;
        next.raining = self.raining;
        next.rng = self.rng.clone();
        for (&uuid, data) in &self.player_data {
            next.join(uuid);
            next.player_data.insert(uuid, data.clone());
            assert!(
                self.grid(uuid).cells.iter().all(Option::is_none),
                "finish or clear crafting before reload"
            );
            let player = self.host.players.get(uuid).unwrap();
            assert!(
                player.given.is_empty(),
                "resolve pending overflow before reload"
            );
            next.host.players.get_mut(uuid).unwrap().selected_slot = player.selected_slot;
            for (&slot, item) in &player.slots {
                let saved = item.to_saved_nbt(&self.host).unwrap();
                next.put(
                    uuid,
                    slot,
                    ItemStack::from_saved_nbt(&next.host, &saved).unwrap(),
                );
            }
        }
        for &pos in &self.hearths {
            next.hearths.insert(pos);
            next.host.level.block_entity(pos).data =
                self.host.level.block_entity_at(pos).unwrap().data.clone();
        }
        next.entity_data = std::mem::take(&mut self.entity_data);
        *self = next;
    }
}

// FakeHost has no live menu. A four-slot SDK container gives each player
// separate grid storage with the same transaction semantics as other items.
impl TestWorld {
    fn grid_pos(&self, player: u128) -> Pos {
        [
            self.host.players.get(player).unwrap().entity as i32,
            i32::MIN,
            0,
        ]
    }

    pub fn grid(&self, player: u128) -> CraftingGrid {
        let cells = self
            .host
            .level
            .block_entity_at(self.grid_pos(player))
            .and_then(|b| b.items.as_ref())
            .map(|items| items.slots.clone())
            .unwrap_or_else(|| vec![None; 4]);
        CraftingGrid::new(2, 2, cells).unwrap()
    }

    pub fn set_grid(&mut self, player: u128, cells: Vec<Option<ItemStack>>) {
        assert_eq!(cells.len(), 4);
        let pos = self.grid_pos(player);
        self.host
            .level
            .block_entity(pos)
            .with_items(4)
            .items
            .as_mut()
            .unwrap()
            .slots = cells;
    }

    pub fn grid_item(&self, player: u128, slot: usize) -> ItemPlace {
        ItemPlace::BlockEntity {
            level: self.host.level.level(),
            pos: self.grid_pos(player),
            side: None,
            slot,
        }
    }

    pub fn free_slot(&self, player: u128) -> Option<i32> {
        (0..36).find(|&slot| self.slot(player, slot).is_none())
    }

    // Ordinary inventory recipes consume one unit per cell. Special recipes
    // such as firewood use their own production commit path.
    pub fn assemble(
        &mut self,
        player: u128,
        recipe: &str,
        kind: &impl CraftingRecipeKind<Value = u8>,
    ) -> Option<i32> {
        let grid = self.grid(player);
        let result = kind.assemble(&1, grid.clone())?;
        let slot = self.free_slot(player)?;
        let sources: Vec<_> = grid
            .cells
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((self.grid_item(player, i), ItemResource::of(s.as_ref()?))))
            .collect();
        let dest = ItemPlace::PlayerSlot { player, slot };
        self.host
            .transaction(|h, tx| {
                for (place, item) in sources {
                    if place.extract(h, tx, &item, 1) != 1 {
                        return Err(());
                    }
                }
                (dest.insert(h, tx, &ItemResource::of(&result), result.count()) == result.count())
                    .then_some(())
                    .ok_or(())
            })
            .ok()?;
        self.crafted(player, recipe, &result);
        Some(slot)
    }
}

mod integration_tests;
mod module_tests;

pub(crate) mod feature;

impl feature::Terrain {
    pub fn update(
        &mut self,
        part: &impl BlockPart,
        state: BlockState,
        direction: Direction,
        neighbour: BlockState,
    ) -> Option<BlockState> {
        let pos = BlockPos::new(6, 70, -8);
        let [x, y, z] = direction.normal();
        let neighbour_pos = pos.offset(x, y, z);
        self.blocks.insert(
            [neighbour_pos.x, neighbour_pos.y, neighbour_pos.z],
            neighbour,
        );
        part.update_shape(
            self,
            &mut UpdateShapeEvent {
                dimension: LevelDimension::Overworld,
                pos,
                state,
                direction,
                neighbour_pos,
                neighbour,
            },
        )
    }

    pub fn break_at<'a>(
        &self,
        [x, y, z]: Pos,
        breaker: Option<u128>,
        tool: Option<&'a ItemStack>,
        drops: &'a mut Vec<ItemDrop>,
    ) -> BlockDropsEvent<'a> {
        BlockDropsEvent {
            dimension: LevelDimension::Overworld,
            pos: BlockPos::new(x, y, z),
            state: self.at([x, y, z]),
            breaker,
            breaker_entity: None,
            block_entity: None,
            tool,
            drops,
            experience: 0,
            cancelled: false,
        }
    }
}
