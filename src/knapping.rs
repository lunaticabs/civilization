//! Slice 2: Interactive rhythm/timing knapping (Candidate B).
//!
//! Players sneak + right-click a sturdy solid surface while holding a knappable rock
//! (`minecraft:flint`, `civilization:obsidian_shard`, `civilization:basalt_chunk`, or
//! `civilization:limestone_chunk`) to place a `civilization:knapping_core`.
//!
//! Flow:
//! 1. Empty-hand right-click (when `progress == 0`) cycles the target head shape.
//! 2. Right-click with a hammerstone (`civilization:basalt_chunk` or `minecraft:cobblestone`)
//!    starts a ticking Actionbar sweet-spot rhythm bar driven by the server block entity.
//! 3. Subsequent right-clicks strike the core:
//!    - Sweet-spot center (40%): Perfect (+1 progress, +2 quality)
//!    - Sweet-spot edge (60%): Good (+1 progress, +1 quality)
//!    - Outside: Miss (+1 flaw; non-flake targets shatter cleanly with direct rock loss at max flaws)
//!    Hammerstones have a probabilistic consumption chance per valid strike.
//! 4. At `stage == 4`, right-click (or break) collects the finished head/flake with quality tier.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use mod_api::{
    Block, BlockEntityEvent, BlockEntityOnLoadEvent, BlockEntityPart, BlockEntityTickEvent,
    BlockEntityTickReply, BlockEntityTicksEvent, BlockFace, BlockKey, BlockPart, BlockProperties,
    BlockShapes, BlockStateProperty, BlockUpdateFlags, BlocksEvent, CanSurviveEvent, Compound,
    Flow, Hand, Host, HostSide, InteractionResult, ItemKey, ItemStack, LevelHost, LevelSide,
    LivingRef, ParticleKey, ParticleOptions, PlayerDestroyedBlockEvent, PushReaction, Registrar,
    RightClickBlockEvent, ServerHost, SoundSource, SupportType, Tag, Text, TriState,
    UseItemOnEvent, UseWithoutItemEvent,
};

pub const KNAPPING_CORE_ID: &str = "civilization:knapping_core";

const MAX_SESSION_DISTANCE_SQ: f64 = 36.0; // 6 blocks
const SESSION_IDLE_LIMIT_TICKS: i32 = 160; // 8 seconds
const STRIKE_COOLDOWN_TICKS: i64 = 7; // 0.35 seconds
const FEEDBACK_DURATION_TICKS: i32 = 14; // 0.7 seconds
const BAR_SEGMENTS: usize = 20;

struct KnappingKeys {
    core_block: BlockKey,
    block_particle: ParticleKey,
    particle_blocks: [BlockKey; 4], // Flint, Obsidian, Basalt, Limestone
    raw_items: [ItemKey; 4],
    outputs: BTreeMap<(Material, Target), ItemKey>,
}

static KNAPPING_KEYS: OnceLock<KnappingKeys> = OnceLock::new();
static ACTIVE_KNAPPERS: Mutex<Vec<u128>> = Mutex::new(Vec::new());

pub fn is_player_knapping(uuid: u128) -> bool {
    ACTIVE_KNAPPERS
        .lock()
        .map(|list| list.contains(&uuid))
        .unwrap_or(false)
}

fn set_player_knapping(uuid: u128, active: bool) {
    if let Ok(mut list) = ACTIVE_KNAPPERS.lock() {
        if active {
            if !list.contains(&uuid) {
                list.push(uuid);
            }
        } else {
            list.retain(|u| *u != uuid);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Material {
    Flint,
    Obsidian,
    Basalt,
    Limestone,
}

impl Material {
    fn index(self) -> usize {
        match self {
            Self::Flint => 0,
            Self::Obsidian => 1,
            Self::Basalt => 2,
            Self::Limestone => 3,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Flint => "flint",
            Self::Obsidian => "obsidian",
            Self::Basalt => "basalt",
            Self::Limestone => "limestone",
        }
    }

    fn from_str(value: &str) -> Option<Self> {
        match value {
            "flint" => Some(Self::Flint),
            "obsidian" => Some(Self::Obsidian),
            "basalt" => Some(Self::Basalt),
            "limestone" => Some(Self::Limestone),
            _ => None,
        }
    }

    fn from_item_id(id: &str) -> Option<Self> {
        match id {
            "minecraft:flint" => Some(Self::Flint),
            "civilization:obsidian_shard" => Some(Self::Obsidian),
            "civilization:basalt_chunk" => Some(Self::Basalt),
            "civilization:limestone_chunk" => Some(Self::Limestone),
            _ => None,
        }
    }

    fn raw_item_id(self) -> &'static str {
        match self {
            Self::Flint => "minecraft:flint",
            Self::Obsidian => "civilization:obsidian_shard",
            Self::Basalt => "civilization:basalt_chunk",
            Self::Limestone => "civilization:limestone_chunk",
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::Flint => "燧石",
            Self::Obsidian => "黑曜石",
            Self::Basalt => "玄武岩",
            Self::Limestone => "石灰岩",
        }
    }

    fn particle_block_id(self) -> &'static str {
        match self {
            Self::Flint => "minecraft:gravel",
            Self::Obsidian => "minecraft:obsidian",
            Self::Basalt => "minecraft:basalt",
            Self::Limestone => "minecraft:calcite",
        }
    }

    fn allowed_targets(self) -> &'static [Target] {
        match self {
            Self::Flint | Self::Obsidian => &[
                Target::Flake,
                Target::Blade,
                Target::Spearhead,
                Target::AxeHead,
            ],
            Self::Basalt => &[Target::Flake, Target::AxeHead],
            Self::Limestone => &[Target::Flake],
        }
    }

    /// Triangle-wave cursor advance per tick (0..=1000 half-cycle).
    fn phase_step(self) -> i32 {
        match self {
            Self::Obsidian => 45, // ~1.1s per sweep
            Self::Flint => 38,    // ~1.3s per sweep
            Self::Basalt | Self::Limestone => 33, // ~1.5s per sweep
        }
    }

    fn max_flaws(self) -> i32 {
        match self {
            Self::Obsidian => 2,
            Self::Flint => 3,
            Self::Basalt => 4,
            Self::Limestone => 4,
        }
    }

    const ALL: [Self; 4] = [Self::Flint, Self::Obsidian, Self::Basalt, Self::Limestone];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Flake,
    Blade,
    Spearhead,
    AxeHead,
}

impl Target {
    fn as_str(self) -> &'static str {
        match self {
            Self::Flake => "flake",
            Self::Blade => "blade",
            Self::Spearhead => "spearhead",
            Self::AxeHead => "axe_head",
        }
    }

    fn from_str(value: &str) -> Option<Self> {
        match value {
            "flake" => Some(Self::Flake),
            "blade" => Some(Self::Blade),
            "spearhead" => Some(Self::Spearhead),
            "axe_head" => Some(Self::AxeHead),
            _ => None,
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::Flake => "石片",
            Self::Blade => "石刀刃",
            Self::Spearhead => "矛头",
            Self::AxeHead => "粗斧坯",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct HammerSpec {
    /// Percentage chance (0..=100) to consume 1 hammerstone item per valid strike.
    consume_chance: u32,
    /// Penalty subtracted from sweet-spot width (0..=1000 scale).
    width_penalty: i32,
}

fn hammer_spec(item_id: &str) -> Option<HammerSpec> {
    match item_id {
        "civilization:basalt_chunk" => Some(HammerSpec {
            consume_chance: 12,
            width_penalty: 0,
        }),
        "minecraft:cobblestone" => Some(HammerSpec {
            consume_chance: 20,
            width_penalty: 100,
        }),
        _ => None,
    }
}

fn hits_required(mat: Material, target: Target) -> i32 {
    match (mat, target) {
        (Material::Flint | Material::Obsidian, Target::Flake) => 2,
        (Material::Flint | Material::Obsidian, Target::Blade | Target::Spearhead) => 3,
        (Material::Flint | Material::Obsidian, Target::AxeHead) => 4,
        (Material::Basalt, Target::Flake) => 4,
        (Material::Basalt, Target::AxeHead) => 5,
        (Material::Limestone, Target::Flake) => 2,
        _ => 2,
    }
}

fn base_sweet_width(mat: Material, target: Target) -> i32 {
    // Out of 1000 (e.g. 240 = 24% of the gauge).
    match (mat, target) {
        (Material::Flint, Target::Flake) => 300,
        (Material::Flint, Target::Blade) => 260,
        (Material::Flint, Target::Spearhead) => 240,
        (Material::Flint, Target::AxeHead) => 220,
        (Material::Obsidian, Target::Flake) => 240,
        (Material::Obsidian, Target::Blade) => 200,
        (Material::Obsidian, Target::Spearhead) => 180,
        (Material::Obsidian, Target::AxeHead) => 160,
        (Material::Basalt, Target::Flake) => 360,
        (Material::Basalt, Target::AxeHead) => 300,
        (Material::Limestone, Target::Flake) => 380,
        _ => 260,
    }
}

fn output_item_id(mat: Material, target: Target) -> Option<&'static str> {
    match (mat, target) {
        (Material::Flint, Target::Flake) => Some("civilization:flint_flake"),
        (Material::Flint, Target::Blade) => Some("civilization:flint_blade"),
        (Material::Flint, Target::Spearhead) => Some("civilization:flint_spearhead"),
        (Material::Flint, Target::AxeHead) => Some("civilization:flint_axe_head"),
        (Material::Obsidian, Target::Flake) => Some("civilization:obsidian_flake"),
        (Material::Obsidian, Target::Blade) => Some("civilization:obsidian_blade"),
        (Material::Obsidian, Target::Spearhead) => Some("civilization:obsidian_spearhead"),
        (Material::Obsidian, Target::AxeHead) => Some("civilization:obsidian_axe_head"),
        (Material::Basalt, Target::Flake) => Some("civilization:basalt_flake"),
        (Material::Basalt, Target::AxeHead) => Some("civilization:basalt_axe_head"),
        (Material::Limestone, Target::Flake) => Some("civilization:limestone_flake"),
        _ => None,
    }
}

fn base_flake_durability(mat: Material) -> i32 {
    match mat {
        Material::Flint => 16,
        Material::Obsidian => 10,
        Material::Basalt => 24,
        Material::Limestone => 8,
    }
}

#[derive(Clone, Copy, Debug)]
enum Quality {
    Crude,
    Standard,
    Keen,
}

impl Quality {
    fn from_score(score: i32, hits: i32, flaws: i32) -> Self {
        let hits = hits.max(1) as f32;
        let avg = (score as f32) / hits;
        if avg >= 1.6 && flaws == 0 {
            Self::Keen
        } else if avg >= 1.0 {
            Self::Standard
        } else {
            Self::Crude
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Crude => "粗糙",
            Self::Standard => "标准",
            Self::Keen => "精良",
        }
    }

    fn durability_multiplier(self) -> f32 {
        match self {
            Self::Crude => 0.75,
            Self::Standard => 1.0,
            Self::Keen => 1.25,
        }
    }
}

fn build_output_stack(
    host: &dyn Host,
    mat: Material,
    target: Target,
    score: i32,
    flaws: i32,
) -> Option<ItemStack> {
    let key = *KNAPPING_KEYS.get()?.outputs.get(&(mat, target))?;
    let mut stack = ItemStack::new(key, 1)?;
    let hits = hits_required(mat, target);
    let quality = Quality::from_score(score, hits, flaws);

    let title = format!(
        "[{}] {}{}",
        quality.label(),
        mat.display_name(),
        target.display_name()
    );
    let lore = vec![
        Text::literal(format!("打制品质：{}", quality.label())),
        Text::literal(format!("失手瑕疵：{flaws}")),
    ];
    let _ = stack.set_display(host, Some(&Text::literal(title)), &lore);

    if target == Target::Flake {
        let adjusted = ((base_flake_durability(mat) as f32) * quality.durability_multiplier())
            .round()
            .max(4.0) as i32;
        if let Tag::Compound(patch) = Tag::compound([("minecraft:max_damage", Tag::Int(adjusted))])
        {
            let _ = stack.apply_components(&patch);
        }
    }
    Some(stack)
}

#[derive(Clone, Debug)]
struct CoreState {
    material: Material,
    target: Target,
    progress: i32,
    flaws: i32,
    quality: i32,
    sweet_center: i32,
    active_player: Option<u128>,
    phase: i32,
    phase_dir: i32,
    idle_ticks: i32,
    last_strike_tick: i64,
    feedback: String,
    feedback_ticks: i32,
}

impl Default for CoreState {
    fn default() -> Self {
        Self {
            material: Material::Flint,
            target: Target::Flake,
            progress: 0,
            flaws: 0,
            quality: 0,
            sweet_center: 500,
            active_player: None,
            phase: 0,
            phase_dir: 1,
            idle_ticks: 0,
            last_strike_tick: -100,
            feedback: String::new(),
            feedback_ticks: 0,
        }
    }
}

impl CoreState {
    fn from_nbt(nbt: &Compound) -> Self {
        let mut s = Self::default();
        for (k, v) in nbt {
            match (k.to_string_lossy().as_str(), v) {
                ("material", Tag::String(val)) => {
                    if let Some(m) = Material::from_str(&val.to_string_lossy()) {
                        s.material = m;
                    }
                }
                ("target", Tag::String(val)) => {
                    if let Some(t) = Target::from_str(&val.to_string_lossy()) {
                        s.target = t;
                    }
                }
                ("progress", Tag::Int(val)) => s.progress = (*val).max(0),
                ("flaws", Tag::Int(val)) => s.flaws = (*val).max(0),
                ("quality", Tag::Int(val)) => s.quality = (*val).max(0),
                ("sweet_center", Tag::Int(val)) => s.sweet_center = (*val).clamp(200, 800),
                ("active_player", Tag::String(val)) => {
                    let raw = val.to_string_lossy();
                    s.active_player = raw.parse::<u128>().ok();
                }
                ("phase", Tag::Int(val)) => s.phase = (*val).clamp(0, 1000),
                ("phase_dir", Tag::Int(val)) => s.phase_dir = if *val < 0 { -1 } else { 1 },
                ("idle_ticks", Tag::Int(val)) => s.idle_ticks = (*val).max(0),
                ("last_strike_tick", Tag::Long(val)) => s.last_strike_tick = *val,
                ("feedback", Tag::String(val)) => s.feedback = val.to_string_lossy(),
                ("feedback_ticks", Tag::Int(val)) => s.feedback_ticks = (*val).max(0),
                _ => {}
            }
        }
        if !s.material.allowed_targets().contains(&s.target) {
            s.target = Target::Flake;
        }
        s
    }

    fn to_nbt(&self) -> Compound {
        let active_str = self
            .active_player
            .map(|u| u.to_string())
            .unwrap_or_default();
        let Tag::Compound(map) = Tag::compound([
            ("material", Tag::String(self.material.as_str().into())),
            ("target", Tag::String(self.target.as_str().into())),
            ("progress", Tag::Int(self.progress)),
            ("flaws", Tag::Int(self.flaws)),
            ("quality", Tag::Int(self.quality)),
            ("sweet_center", Tag::Int(self.sweet_center)),
            ("active_player", Tag::String(active_str.as_str().into())),
            ("phase", Tag::Int(self.phase)),
            ("phase_dir", Tag::Int(self.phase_dir)),
            ("idle_ticks", Tag::Int(self.idle_ticks)),
            ("last_strike_tick", Tag::Long(self.last_strike_tick)),
            ("feedback", Tag::String(self.feedback.as_str().into())),
            ("feedback_ticks", Tag::Int(self.feedback_ticks)),
        ]) else {
            unreachable!()
        };
        map
    }

    fn clear_session(&mut self) {
        if let Some(uuid) = self.active_player.take() {
            set_player_knapping(uuid, false);
        }
        self.phase = 0;
        self.phase_dir = 1;
        self.idle_ticks = 0;
        self.feedback.clear();
        self.feedback_ticks = 0;
    }

    fn visual_stage(&self) -> i32 {
        let hits = hits_required(self.material, self.target);
        if self.progress >= hits {
            4
        } else if self.progress == 0 {
            0
        } else {
            ((self.progress * 3) / hits).clamp(1, 3)
        }
    }

    fn format_gauge(&self, width_penalty: i32) -> String {
        let hits = hits_required(self.material, self.target);
        let width = (base_sweet_width(self.material, self.target) - width_penalty).max(100);
        let half = width / 2;
        let lo = (self.sweet_center - half).clamp(0, 1000);
        let hi = (self.sweet_center + half).clamp(0, 1000);

        let mut bar = String::with_capacity(BAR_SEGMENTS * 4);
        let cursor_idx = ((self.phase * (BAR_SEGMENTS as i32 - 1)) / 1000)
            .clamp(0, BAR_SEGMENTS as i32 - 1) as usize;
        let lo_idx =
            ((lo * (BAR_SEGMENTS as i32 - 1)) / 1000).clamp(0, BAR_SEGMENTS as i32 - 1) as usize;
        let hi_idx = ((hi * (BAR_SEGMENTS as i32 - 1)) / 1000)
            .clamp(lo_idx as i32, BAR_SEGMENTS as i32 - 1) as usize;

        bar.push('[');
        for i in 0..BAR_SEGMENTS {
            if i == cursor_idx {
                bar.push('◆');
            } else if i == lo_idx || i == hi_idx {
                bar.push('|');
            } else if i > lo_idx && i < hi_idx {
                bar.push('═');
            } else {
                bar.push('░');
            }
        }
        bar.push(']');

        let flaw_text = if self.target == Target::Flake {
            format!("瑕疵:{}(石片不碎)", self.flaws)
        } else {
            format!("瑕疵:{}/{}", self.flaws, self.material.max_flaws())
        };
        let suffix = if self.feedback_ticks > 0 && !self.feedback.is_empty() {
            format!(" {}", self.feedback)
        } else {
            String::new()
        };

        format!(
            "{}·{} [{}/{}] {} {}{}",
            self.material.display_name(),
            self.target.display_name(),
            self.progress,
            hits,
            bar,
            flaw_text,
            suffix
        )
    }
}

fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn next_sweet_center(pos: [i32; 3], tick: i64, progress: i32, flaws: i32) -> i32 {
    let seed = ((pos[0] as u64).wrapping_mul(0x9e37_79b1))
        ^ ((pos[1] as u64).wrapping_mul(0x85eb_ca77))
        ^ ((pos[2] as u64).wrapping_mul(0xc2b2_ae3d))
        ^ ((tick as u64).wrapping_mul(0x27d4_eb2f))
        ^ (((progress << 8) | flaws) as u64);
    220 + (mix64(seed) % 561) as i32
}

fn spawn_chip_particles(
    host: &mut dyn ServerHost,
    level: mod_api::LevelRef,
    pos: [i32; 3],
    mat: Material,
    count: i32,
    speed: f64,
) {
    let Some(keys) = KNAPPING_KEYS.get() else {
        return;
    };
    let bkey = keys.particle_blocks[mat.index()];
    let state = host.block_state_default(bkey);
    let opts = ParticleOptions::simple(keys.block_particle);
    let at = [
        f64::from(pos[0]) + 0.5,
        f64::from(pos[1]) + 0.28,
        f64::from(pos[2]) + 0.5,
    ];
    let _ = level.send_particles(host, &opts, state, at, [0.18, 0.12, 0.18], speed, count);
}

fn core_shapes() -> BlockShapes {
    let mut values = BTreeMap::new();
    values.insert("0".to_owned(), vec![[0.1875, 0.0, 0.1875, 0.8125, 0.375, 0.8125]]);
    values.insert("1".to_owned(), vec![[0.1875, 0.0, 0.25, 0.8125, 0.3125, 0.75]]);
    values.insert("2".to_owned(), vec![[0.25, 0.0, 0.25, 0.75, 0.25, 0.75]]);
    values.insert("3".to_owned(), vec![[0.25, 0.0, 0.3125, 0.75, 0.1875, 0.6875]]);
    values.insert("4".to_owned(), vec![[0.25, 0.0, 0.3125, 0.75, 0.125, 0.6875]]);
    BlockShapes {
        properties: vec!["stage".to_owned()],
        values,
        default: None,
    }
}

pub fn declare_blocks(event: &mut BlocksEvent<'_>) {
    let mut block = Block::new(KNAPPING_CORE_ID, "minecraft:moss_carpet").with_item(false);
    block.properties = BlockProperties {
        hardness: Some(0.3),
        explosion_resistance: Some(0.5),
        requires_tool: Some(false),
        map_color: Some(11),
        sounds: Some("minecraft:stone".to_owned()),
        push_reaction: Some(PushReaction::Popped),
        occludes: Some(false),
        replaceable: Some(false),
        ..BlockProperties::default()
    };
    block.state_properties.insert(
        "material".to_owned(),
        BlockStateProperty::Enum {
            values: vec![
                "flint".to_owned(),
                "obsidian".to_owned(),
                "basalt".to_owned(),
                "limestone".to_owned(),
            ],
        },
    );
    block.state_properties.insert(
        "stage".to_owned(),
        BlockStateProperty::Enum {
            values: vec![
                "0".to_owned(),
                "1".to_owned(),
                "2".to_owned(),
                "3".to_owned(),
                "4".to_owned(),
            ],
        },
    );
    block
        .default_state
        .insert("material".to_owned(), "flint".to_owned());
    block.default_state.insert("stage".to_owned(), "0".to_owned());
    block.shapes = Some(core_shapes());
    block.collision_shapes = Some(core_shapes());
    event.blocks.push(block);
}

#[derive(Clone, Copy)]
struct KnappingCoreBlockPart;

#[derive(Clone, Copy)]
struct KnappingCoreEntityPart;

fn collect_finished_head(
    host: &mut dyn ServerHost,
    player: mod_api::PlayerRef,
    level: mod_api::LevelRef,
    pos: [i32; 3],
    state: &CoreState,
) -> InteractionResult {
    if let Some(stack) =
        build_output_stack(host, state.material, state.target, state.quality, state.flaws)
    {
        let q = Quality::from_score(
            state.quality,
            hits_required(state.material, state.target),
            state.flaws,
        );
        let msg = format!(
            "已收取 [{}] {}{}",
            q.label(),
            state.material.display_name(),
            state.target.display_name()
        );
        if player.give_stack(host, stack.clone()).is_err() {
            let _ = level.spawn_item(
                host,
                f64::from(pos[0]) + 0.5,
                f64::from(pos[1]) + 0.25,
                f64::from(pos[2]) + 0.5,
                stack,
                0,
            );
        }
        let _ = player.action_bar(host, Text::literal(msg));
    }
    let _ = level.remove_block(host, pos, false);
    let _ = level.play_sound(
        host,
        "minecraft:entity.item.pickup",
        [
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]) + 0.2,
            f64::from(pos[2]) + 0.5,
        ],
        SoundSource::Blocks,
        0.6,
        1.15,
    );
    let _ = LivingRef::new(player.entity()).swing(host, Hand::Main, true);
    InteractionResult::Success
}

fn handle_empty_or_collect(
    host: &mut dyn ServerHost,
    player: mod_api::PlayerRef,
    level: mod_api::LevelRef,
    pos: [i32; 3],
) -> InteractionResult {
    let Some(be) = host.block_entity(level, pos) else {
        return InteractionResult::Pass;
    };
    let mut state = be
        .data(host)
        .map(|d| CoreState::from_nbt(&d))
        .unwrap_or_default();

    if state.visual_stage() == 4 {
        return collect_finished_head(host, player, level, pos, &state);
    }

    if state.progress == 0 {
        let targets = state.material.allowed_targets();
        let cur = targets.iter().position(|t| *t == state.target).unwrap_or(0);
        let next = targets[(cur + 1) % targets.len()];
        state.target = next;
        state.clear_session();
        let hits = hits_required(state.material, next);
        let _ = be.replace_data(host, state.to_nbt());
        let _ = level.play_sound(
            host,
            "minecraft:ui.button.click",
            [
                f64::from(pos[0]) + 0.5,
                f64::from(pos[1]) + 0.2,
                f64::from(pos[2]) + 0.5,
            ],
            SoundSource::Blocks,
            0.35,
            1.4,
        );
        let hint = if targets.len() == 1 {
            format!(
                "[{}·{}] 仅可打制练习石片 (需{}次) | 持玄武岩块/圆石右键开敲",
                state.material.display_name(),
                next.display_name(),
                hits
            )
        } else {
            format!(
                "切换目标: [{}·{}] (需{}次) | 持玄武岩块/圆石右键开敲",
                state.material.display_name(),
                next.display_name(),
                hits
            )
        };
        let _ = player.action_bar(host, Text::literal(hint));
        return InteractionResult::Success;
    }

    let _ = player.action_bar(
        host,
        Text::literal("打制进行中：请手持玄武岩块或圆石右键继续敲击"),
    );
    InteractionResult::Consume
}

#[mod_api::horizon_part]
impl BlockPart for KnappingCoreBlockPart {
    fn can_survive(&self, level: &dyn LevelHost, event: &mut CanSurviveEvent) -> Option<bool> {
        let below = [event.pos.x, event.pos.y - 1, event.pos.z];
        level.face_sturdy(below, BlockFace::Up, SupportType::Full)
    }

    fn use_without_item(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseWithoutItemEvent<'_>,
    ) -> Option<InteractionResult> {
        let player = host.player(event.click.player)?;
        let level = player.level(host)?;
        Some(handle_empty_or_collect(host, player, level, event.click.pos))
    }

    fn use_item_on(
        &self,
        host: &mut dyn ServerHost,
        event: &mut UseItemOnEvent<'_>,
    ) -> Option<InteractionResult> {
        if event.click.hand != Hand::Main {
            return None;
        }
        let Some(stack) = event.click.stack else {
            return None;
        };
        let player = host.player(event.click.player)?;
        let level = player.level(host)?;
        let pos = event.click.pos;
        let Some(be) = host.block_entity(level, pos) else {
            return None;
        };
        let mut core = be
            .data(host)
            .map(|d| CoreState::from_nbt(&d))
            .unwrap_or_default();

        if core.visual_stage() == 4 {
            return Some(collect_finished_head(host, player, level, pos, &core));
        }

        let held_id = stack.item().id(host);
        if held_id == "civilization:sandstone_chunk" {
            let _ = player.action_bar(host, Text::literal("砂岩太软易碎，不能当作锤石"));
            return Some(InteractionResult::Consume);
        }
        if held_id == "civilization:obsidian_shard" {
            let _ = player.action_bar(host, Text::literal("黑曜石太脆易反震碎裂，不能当作锤石"));
            return Some(InteractionResult::Consume);
        }
        let Some(hammer) = hammer_spec(&held_id) else {
            if core.progress == 0 {
                let _ = player.action_bar(
                    host,
                    Text::literal("空手右键切换器型 | 持玄武岩块或圆石右键开敲"),
                );
            } else {
                let _ = player.action_bar(
                    host,
                    Text::literal("请手持玄武岩块或圆石右键继续敲击"),
                );
            }
            return Some(InteractionResult::Consume);
        };

        let uuid = player.uuid();
        if let Some(owner) = core.active_player {
            if owner != uuid {
                let _ = player.action_bar(host, Text::literal("该石核正在被其他玩家打制"));
                return Some(InteractionResult::Consume);
            }
        }

        let now = level.game_time(host).unwrap_or(0);

        // First tap enters the active rhythm window without judging a miss.
        if core.active_player.is_none() {
            core.active_player = Some(uuid);
            set_player_knapping(uuid, true);
            core.phase = 0;
            core.phase_dir = 1;
            core.idle_ticks = 0;
            core.last_strike_tick = now;
            core.feedback = "找准时机再次右键!".to_owned();
            core.feedback_ticks = 20;
            let _ = be.replace_data(host, core.to_nbt());
            let _ = player.action_bar(host, Text::literal(core.format_gauge(hammer.width_penalty)));
            return Some(InteractionResult::Success);
        }

        // Ignore rapid accidental double taps during cooldown.
        if now - core.last_strike_tick < STRIKE_COOLDOWN_TICKS {
            return Some(InteractionResult::Consume);
        }
        core.last_strike_tick = now;
        core.idle_ticks = 0;

        let living = LivingRef::new(player.entity());
        let _ = living.swing(host, Hand::Main, true);

        let width = (base_sweet_width(core.material, core.target) - hammer.width_penalty).max(100);
        let dist = (core.phase - core.sweet_center).abs();
        let center_half = width * 2 / 10; // Center 40% of sweet spot
        let outer_half = width / 2;

        let sound_pitch;
        let chip_count;
        let mut consumed_msg = "";

        if dist <= center_half {
            core.progress += 1;
            core.quality += 2;
            core.feedback = "✦ 完美!".to_owned();
            sound_pitch = 1.65_f32;
            chip_count = 10;
        } else if dist <= outer_half {
            core.progress += 1;
            core.quality += 1;
            core.feedback = "✓ 命中".to_owned();
            sound_pitch = 1.25_f32;
            chip_count = 7;
        } else {
            core.flaws += 1;
            core.feedback = "× 偏了!".to_owned();
            sound_pitch = 0.55_f32;
            chip_count = 4;
        }
        core.feedback_ticks = FEEDBACK_DURATION_TICKS;

        // Probabilistic hammerstone consumption (survival only).
        let is_creative = player.is_creative(host).unwrap_or(false);
        if !is_creative {
            let roll = mix64(
                (now as u64)
                    ^ ((pos[0] as u64).wrapping_mul(31))
                    ^ ((pos[2] as u64).wrapping_mul(97))
                    ^ ((core.progress * 17 + core.flaws * 53) as u64),
            ) % 100;
            if roll < u64::from(hammer.consume_chance) {
                let next_stack = stack.clone().shrink(1);
                let _ = living.set_hand_item(host, Hand::Main, next_stack);
                consumed_msg = "（锤石崩损 -1）";
            }
        }

        let center = [
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]) + 0.2,
            f64::from(pos[2]) + 0.5,
        ];

        // Shatter check (flake is protected for new players; non-flake loses the rock directly).
        if core.target != Target::Flake && core.flaws >= core.material.max_flaws() {
            core.clear_session();
            spawn_chip_particles(host, level, pos, core.material, 18, 0.14);
            let _ = level.play_sound(
                host,
                "minecraft:block.glass.break",
                center,
                SoundSource::Blocks,
                0.7,
                0.7,
            );
            let _ = level.play_sound(
                host,
                "minecraft:block.stone.break",
                center,
                SoundSource::Blocks,
                0.8,
                0.65,
            );
            let _ = level.remove_block(host, pos, false);
            let _ = player.action_bar(
                host,
                Text::literal(format!(
                    "失手过多，{}石核崩裂报废！{consumed_msg}",
                    core.material.display_name()
                )),
            );
            return Some(InteractionResult::Success);
        }

        spawn_chip_particles(host, level, pos, core.material, chip_count, 0.08);
        let _ = level.play_sound(
            host,
            "minecraft:block.stone.hit",
            center,
            SoundSource::Blocks,
            0.7,
            sound_pitch,
        );

        let hits = hits_required(core.material, core.target);
        if core.progress >= hits {
            core.clear_session();
            let _ = be.replace_data(host, core.to_nbt());
            let _ = host.set_block_property(pos, "stage", "4");
            let _ = level.play_sound(
                host,
                "minecraft:block.amethyst_block.chime",
                center,
                SoundSource::Blocks,
                0.7,
                1.35,
            );
            let q = Quality::from_score(core.quality, hits, core.flaws);
            let _ = player.action_bar(
                host,
                Text::literal(format!(
                    "打制完成！[{}] {}{} — 右键收取{consumed_msg}",
                    q.label(),
                    core.material.display_name(),
                    core.target.display_name()
                )),
            );
            return Some(InteractionResult::Success);
        }

        // Shift sweet spot after each successful hit so rhythm stays engaging.
        if dist <= outer_half {
            core.sweet_center = next_sweet_center(pos, now, core.progress, core.flaws);
            let next_stage = core.visual_stage().to_string();
            let _ = host.set_block_property(pos, "stage", &next_stage);
        }
        let _ = be.replace_data(host, core.to_nbt());
        let msg = if consumed_msg.is_empty() {
            core.format_gauge(hammer.width_penalty)
        } else {
            format!("{} {consumed_msg}", core.format_gauge(hammer.width_penalty))
        };
        let _ = player.action_bar(host, Text::literal(msg));
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockPart for KnappingCoreEntityPart {}

#[mod_api::horizon_part]
impl BlockEntityPart for KnappingCoreEntityPart {
    fn block_entity(
        &self,
        _level: LevelSide,
        event: &mut BlockEntityEvent<'_>,
    ) -> Option<Compound> {
        if event.block == KNAPPING_CORE_ID {
            Some(CoreState::default().to_nbt())
        } else {
            None
        }
    }

    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == KNAPPING_CORE_ID {
            event.ticks = true;
        }
    }

    fn block_entity_on_load(&self, mut host: HostSide<'_>, event: &mut BlockEntityOnLoadEvent) {
        let HostSide::Server(server) = host.reborrow() else {
            return;
        };
        let Some(data) = event.entity.data(server) else {
            return;
        };
        let mut core = CoreState::from_nbt(&data);
        if core.active_player.is_some() {
            core.clear_session();
            let _ = event.entity.replace_data(server, core.to_nbt());
        }
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.id() != KNAPPING_CORE_ID {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        }
        let mut core = CoreState::from_nbt(&event.entity.nbt);
        let Some(uuid) = core.active_player else {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        };

        let Some(player) = host.player(uuid) else {
            core.clear_session();
            event.entity.nbt = core.to_nbt();
            return;
        };

        let pos = event.pos;
        let too_far = player.entity().position(host).is_some_and(|p| {
            let dx = p[0] - (f64::from(pos[0]) + 0.5);
            let dy = p[1] - (f64::from(pos[1]) + 0.25);
            let dz = p[2] - (f64::from(pos[2]) + 0.5);
            dx * dx + dy * dy + dz * dz > MAX_SESSION_DISTANCE_SQ
        });
        let held = LivingRef::new(player.entity()).hand_item(host, Hand::Main);
        let hammer = held.as_ref().and_then(|s| hammer_spec(&s.item().id(host)));

        core.idle_ticks += 1;
        if too_far || hammer.is_none() || core.idle_ticks >= SESSION_IDLE_LIMIT_TICKS {
            core.clear_session();
            event.entity.nbt = core.to_nbt();
            let _ = player.action_bar(host, Text::literal("已暂停打制，进度已保留"));
            return;
        }

        let hammer = hammer.unwrap();
        let step = core.material.phase_step();
        core.phase += step * core.phase_dir;
        if core.phase >= 1000 {
            core.phase = 1000;
            core.phase_dir = -1;
        } else if core.phase <= 0 {
            core.phase = 0;
            core.phase_dir = 1;
        }

        if core.feedback_ticks > 0 {
            core.feedback_ticks -= 1;
        }

        if core.idle_ticks % 2 == 0 {
            let _ = player.action_bar(host, Text::literal(core.format_gauge(hammer.width_penalty)));
        }

        event.entity.nbt = core.to_nbt();
    }
}

pub fn on_right_click_block(host: &mut HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
    let HostSide::Server(server) = host.reborrow() else {
        return Flow::Continue;
    };
    if event.click.hand != Hand::Main {
        return Flow::Continue;
    }
    let Some(stack) = event.click.stack else {
        return Flow::Continue;
    };
    let Some(player) = server.player(event.click.player) else {
        return Flow::Continue;
    };
    if !player.entity().is_shift_key_down(server).unwrap_or(false) {
        return Flow::Continue;
    }

    let held_id = stack.item().id(server);
    if held_id == "civilization:sandstone_chunk" {
        let _ = player.action_bar(
            server,
            Text::literal("砂岩颗粒粗糙，无法打制刃具，可留作磨石原料"),
        );
        *event.use_block = TriState::False;
        *event.use_item = TriState::False;
        *event.cancellation_result = InteractionResult::Consume;
        return Flow::Cancel;
    }
    let Some(mat) = Material::from_item_id(&held_id) else {
        return Flow::Continue;
    };

    let Some(level) = player.level(server) else {
        return Flow::Continue;
    };
    // Avoid nesting knapping cores when shift-clicking an existing one.
    if level
        .block_state(server, event.click.pos)
        .is_some_and(|s| s.block().id(server) == KNAPPING_CORE_ID)
    {
        return Flow::Continue;
    }

    let face = event.click.hit.face;
    let target_pos = [
        event.click.pos[0] + face[0],
        event.click.pos[1] + face[1],
        event.click.pos[2] + face[2],
    ];
    let below = [target_pos[0], target_pos[1] - 1, target_pos[2]];
    let is_target_air = level
        .block_state(server, target_pos)
        .is_some_and(|s| s.block().id(server) == "minecraft:air");
    let sturdy_below = level
        .block_face_sturdy(server, below, BlockFace::Up, SupportType::Full)
        .unwrap_or(false);
    if !is_target_air || !sturdy_below {
        let _ = player.action_bar(server, Text::literal("请在平坦坚硬的实心表面放置石核"));
        return Flow::Continue;
    }

    let Some(keys) = KNAPPING_KEYS.get() else {
        return Flow::Continue;
    };
    let Some(default_state) = server.block_state_default(keys.core_block) else {
        return Flow::Continue;
    };
    if level
        .set_block(server, target_pos, default_state, BlockUpdateFlags::CLIENTS)
        .is_err()
    {
        return Flow::Continue;
    }
    let _ = server.set_block_property(target_pos, "material", mat.as_str());
    let _ = server.set_block_property(target_pos, "stage", "0");

    let initial = CoreState {
        material: mat,
        target: Target::Flake,
        ..CoreState::default()
    };
    if let Some(be) = server.block_entity(level, target_pos) {
        let _ = be.replace_data(server, initial.to_nbt());
    }

    let living = LivingRef::new(player.entity());
    if !player.is_creative(server).unwrap_or(false) {
        let next_stack = stack.clone().shrink(1);
        let _ = living.set_hand_item(server, Hand::Main, next_stack);
    }

    let _ = level.play_sound(
        server,
        "minecraft:block.stone.place",
        [
            f64::from(target_pos[0]) + 0.5,
            f64::from(target_pos[1]) + 0.2,
            f64::from(target_pos[2]) + 0.5,
        ],
        SoundSource::Blocks,
        0.7,
        1.0,
    );
    let _ = living.swing(server, Hand::Main, true);
    let _ = player.action_bar(
        server,
        Text::literal(format!(
            "已放置 [{}·石片] | 空手右键切换器型 | 持玄武岩块/圆石右键开敲",
            mat.display_name()
        )),
    );

    *event.use_block = TriState::False;
    *event.use_item = TriState::False;
    *event.cancellation_result = InteractionResult::Success;
    Flow::Cancel
}

pub fn on_player_destroyed_block(
    host: &mut dyn ServerHost,
    event: &mut PlayerDestroyedBlockEvent,
) {
    if event.state.block().id(host) != KNAPPING_CORE_ID {
        return;
    }
    let Some(player) = host.players().acting_player() else {
        return;
    };
    if player.is_creative(host).unwrap_or(false) {
        return;
    }
    let Some(level) = player.level(host) else {
        return;
    };
    let Some(nbt) = event.block_entity.as_ref() else {
        return;
    };
    let Some(keys) = KNAPPING_KEYS.get() else {
        return;
    };
    let core = CoreState::from_nbt(nbt);
    if let Some(uuid) = core.active_player {
        set_player_knapping(uuid, false);
    }
    let pos = event.pos;

    let drop = if core.visual_stage() == 4 {
        build_output_stack(host, core.material, core.target, core.quality, core.flaws)
    } else if core.progress == 0 {
        ItemStack::new(keys.raw_items[core.material.index()], 1)
    } else {
        None
    };

    if let Some(stack) = drop {
        let _ = level.spawn_item(
            host,
            f64::from(pos[0]) + 0.5,
            f64::from(pos[1]) + 0.25,
            f64::from(pos[2]) + 0.5,
            stack,
            0,
        );
    }
}

pub fn register(r: &mut dyn Registrar) {
    let core_block = r.block_key(KNAPPING_CORE_ID);
    r.block_part(core_block, KnappingCoreBlockPart);

    let be_key = r
        .block_entity_type(KNAPPING_CORE_ID)
        .blocks(&[KNAPPING_CORE_ID])
        .build();
    let _ = r.block_entity_part(&be_key, KnappingCoreEntityPart);

    let block_particle = r.particle_key("minecraft:block");
    let particle_blocks = [
        r.block_key(Material::Flint.particle_block_id()),
        r.block_key(Material::Obsidian.particle_block_id()),
        r.block_key(Material::Basalt.particle_block_id()),
        r.block_key(Material::Limestone.particle_block_id()),
    ];
    let raw_items = [
        r.item_key(Material::Flint.raw_item_id()),
        r.item_key(Material::Obsidian.raw_item_id()),
        r.item_key(Material::Basalt.raw_item_id()),
        r.item_key(Material::Limestone.raw_item_id()),
    ];
    let mut outputs = BTreeMap::new();
    for mat in Material::ALL {
        for &target in mat.allowed_targets() {
            if let Some(id) = output_item_id(mat, target) {
                outputs.insert((mat, target), r.item_key(id));
            }
        }
    }
    let _ = KNAPPING_KEYS.set(KnappingKeys {
        core_block,
        block_particle,
        particle_blocks,
        raw_items,
        outputs,
    });
}
