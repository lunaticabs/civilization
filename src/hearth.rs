//! Ground firewood doubles as a cutting surface, bundling pile and hearth.
pub(crate) mod bundling;
pub(crate) mod remainder;
use crate::tinder::{AMADOU, BARK, FLUFF, PUNK};
use mod_api::*;
use std::sync::OnceLock;

const HEARTH: &str = "civilization:hearth";
const WOOD: &str = "civilization:firewood";
const BUNDLE: &str = "civilization:firewood_bundle";
const NEST: &str = "civilization:tinder_nest";
const DRILL: &str = "civilization:hand_drill";
const ASH: &str = "civilization:wood_ash";
const STICK: &str = "minecraft:stick";
struct Keys {
    block: BlockKey,
    wood: ItemKey,
    stick: ItemKey,
    cord: ItemKey,
    bundle: ItemKey,
    tinder: [ItemKey; 4],
    bark: ItemKey,
    ash: ItemKey,
}
static KEYS: OnceLock<Keys> = OnceLock::new();

// The defaults hook runs before datapack tags are available.
pub fn stack_limit(id: &str) -> Option<u32> {
    let name = id.strip_prefix("minecraft:")?;
    match name.strip_prefix("stripped_").unwrap_or(name) {
        "stick" => Some(1),
        "crimson_stem" | "warped_stem" | "bamboo_block" => Some(1),
        n if n.ends_with("_log") || n.ends_with("_wood") || n.ends_with("_hyphae") => Some(1),
        _ => None,
    }
}

pub fn items(e: &mut ItemsEvent) {
    for (id, size) in [
        (WOOD, 8),
        (BUNDLE, 1),
        (NEST, 16),
        (DRILL, 1),
        (ASH, 64),
        ("civilization:fireboard", 8),
    ] {
        let mut item = Item::new(id, "minecraft:stick");
        item.max_stack_size = Some(size);
        item.components
            .push(("minecraft:cooking_fuel".into(), None));
        e.items.push(item);
    }
}
pub fn blocks(e: &mut BlocksEvent) {
    let mut b = Block::new(HEARTH, "minecraft:moss_carpet").with_item(false);
    b.properties = BlockProperties {
        hardness: Some(0.4),
        occludes: Some(false),
        replaceable: Some(false),
        push_reaction: Some(PushReaction::Popped),
        ..Default::default()
    };
    b.state_properties.insert(
        "stage".into(),
        BlockStateProperty::Enum {
            values: stages().map(String::from).collect(),
        },
    );
    b.default_state.insert("stage".into(), "unlit".into());
    let shapes = BlockShapes {
        properties: vec!["stage".into()],
        values: stages()
            .map(|stage| {
                let bounds = match stage {
                    stage if PILES.contains(&stage) => return (stage.into(), pile_shapes(stage)),
                    "ash" => [0.125, 0., 0.125, 0.875, 0.125, 0.875],
                    _ => [0.0625, 0., 0.0625, 0.9375, 0.3125, 0.9375],
                };
                (stage.into(), vec![bounds])
            })
            .collect(),
        default: None,
    };
    b.shapes = Some(shapes.clone());
    b.collision_shapes = Some(shapes);
    e.blocks.push(b);
}
pub fn register(r: &mut dyn Registrar) {
    let block = r.block_key(HEARTH);
    let _ = KEYS.set(Keys {
        block,
        wood: r.item_key(WOOD),
        stick: r.item_key(STICK),
        cord: r.item_key(crate::tools::FIBER_CORD_ID),
        bundle: r.item_key(BUNDLE),
        tinder: [NEST, FLUFF, PUNK, AMADOU].map(|id| r.item_key(id)),
        bark: r.item_key(BARK),
        ash: r.item_key(ASH),
    });
    bundling::register(r);
    r.block_part(block, HearthBlock);
    let be = r.block_entity_type(HEARTH).blocks(&[HEARTH]).build();
    let _ = r.block_entity_part(&be, Hearth);
}

const PILES: [&str; 4] = ["stack_1", "stack_2", "stack_3", "stack_4"];

fn stages() -> impl Iterator<Item = &'static str> {
    ["unlit", "small", "roaring", "banked", "ash"]
        .into_iter()
        .chain(PILES)
}

// Cross sections in model pixels, from the ground up. Each row spans the
// length of the bundle. Keep the rope and the irregular ends inside its bounds.
fn pile_shapes(stage: &str) -> Vec<[f64; 6]> {
    let bands: &[(u8, u8, u8)] = match stage {
        "stack_1" => &[(0, 5, 8), (5, 7, 6)],
        "stack_2" => &[(0, 2, 8), (2, 7, 12), (7, 10, 8)],
        "stack_3" => &[
            (0, 3, 10),
            (3, 5, 12),
            (5, 8, 14),
            (8, 10, 12),
            (10, 13, 10),
        ],
        "stack_4" => &[(0, 2, 10), (2, 12, 16), (12, 15, 10)],
        _ => unreachable!(),
    };
    bands
        .iter()
        .map(|&(bottom, top, width)| {
            let half = f64::from(width) / 32.;
            [
                0.,
                f64::from(bottom) / 16.,
                0.5 - half,
                1.,
                f64::from(top) / 16.,
                0.5 + half,
            ]
        })
        .collect()
}

// Fuel is stored in tenths of a tick so banking never loses precision.
const UNIT: i32 = 105 * 20 * 10;
const HOT: i32 = 45 * 20;
#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Tinder {
    #[default]
    None,
    Nest,
    Fluff,
    Punk,
    Amadou,
}
impl Tinder {
    fn read(value: i32) -> Self {
        match value {
            1 => Self::Nest,
            2 => Self::Fluff,
            3 => Self::Punk,
            4 => Self::Amadou,
            _ => Self::None,
        }
    }
    fn sparks(self) -> bool {
        matches!(self, Self::Punk | Self::Amadou)
    }
    fn key(self, k: &Keys) -> Option<ItemKey> {
        k.tinder.get((self as usize).checked_sub(1)?).copied()
    }
}
#[derive(Default, Debug, PartialEq)]
struct Fire {
    groups: u8,
    wood: i32,
    tinder: Tinder,
    bark: bool,
    cuts: i32,
    drill: i32,
    fuel: i32,
    heat: i32,
    banked: bool,
    ash: i32,
    dimension: String,
}
impl Fire {
    fn read(data: &Compound) -> Self {
        let mut f = Self::default();
        for (key, value) in data {
            match (key.to_string_lossy().as_str(), value) {
                ("groups", Tag::Int(v)) => f.groups = (*v).clamp(0, bundling::MAX.into()) as u8,
                ("wood", Tag::Int(v)) => f.wood = *v,
                ("nest", Tag::Int(v)) => f.tinder = Tinder::read(*v),
                ("bark", Tag::Int(v)) => f.bark = *v != 0,
                ("cuts", Tag::Int(v)) => f.cuts = *v,
                ("drill", Tag::Int(v)) => f.drill = *v,
                ("fuel", Tag::Int(v)) => f.fuel = *v,
                ("heat", Tag::Int(v)) => f.heat = *v,
                ("banked", Tag::Int(v)) => f.banked = *v != 0,
                ("ash", Tag::Int(v)) => f.ash = *v,
                ("dimension", Tag::String(v)) => f.dimension = v.to_string_lossy(),
                _ => {}
            }
        }
        f
    }
    fn save(&self) -> Compound {
        let Tag::Compound(data) = Tag::compound([
            ("groups", Tag::Int(self.groups.into())),
            ("wood", Tag::Int(self.wood)),
            ("nest", Tag::Int(self.tinder as i32)),
            ("bark", Tag::Int(self.bark as i32)),
            ("cuts", Tag::Int(self.cuts)),
            ("drill", Tag::Int(self.drill)),
            ("fuel", Tag::Int(self.fuel)),
            ("heat", Tag::Int(self.heat)),
            ("banked", Tag::Int(self.banked as i32)),
            ("ash", Tag::Int(self.ash)),
            ("dimension", Tag::String(self.dimension.as_str().into())),
        ]) else {
            unreachable!()
        };
        data
    }
    fn stage(&self) -> &'static str {
        if self.groups > 0 {
            PILES[usize::from(self.groups - 1)]
        } else if self.fuel == 0 {
            if self.ash > 0 { "ash" } else { "unlit" }
        } else if self.banked {
            "banked"
        } else if self.heat >= HOT {
            "roaring"
        } else {
            "small"
        }
    }
    fn tie_bundle(&mut self) -> bool {
        if self.tinder != Tinder::None
            || self.wood <= 0
            || self.wood > bundling::CAPACITY
            || self.wood % 8 != 0
        {
            return false;
        }
        self.groups = (self.wood / 8) as u8;
        self.wood = 0;
        self.cuts = 0;
        true
    }
    fn cut(&mut self, axe: bool) -> i32 {
        if self.wood == 0 || self.tinder != Tinder::None {
            return 0;
        }
        self.cuts += 1;
        if !axe && self.cuts < 3 {
            return 0;
        }
        self.wood -= 1;
        self.cuts = 0;
        if axe { 2 } else { 1 }
    }

    fn drill(&mut self, speed: i32) -> bool {
        let rate = match self.tinder {
            Tinder::Nest => 1,
            Tinder::Fluff => 2,
            _ => return false,
        };
        self.ignite(speed, rate)
    }
    fn strike(&mut self, speed: i32) -> bool {
        let rate = match self.tinder {
            Tinder::Punk => 4,
            Tinder::Amadou => 8,
            _ => return false,
        };
        self.ignite(speed, rate)
    }
    fn ignite(&mut self, speed: i32, rate: i32) -> bool {
        if self.wood == 0 || speed == 0 {
            return false;
        }
        self.drill += rate * if self.bark && speed == 1 { 2 } else { speed };
        if self.drill < 40 {
            return false;
        }
        self.fuel = self.wood * UNIT;
        self.wood = 0;
        self.tinder = Tinder::None;
        self.bark = false;
        self.drill = 0;
        self.cuts = 0;
        true
    }

    fn tick(&mut self, rain: bool) {
        if self.fuel == 0 {
            return;
        }
        let cost = if self.banked { 1 } else { 10 };
        let old = self.fuel;
        self.fuel = (old - cost * if rain { 4 } else { 1 }).max(0);
        if self.fuel == 0 || (old - 1) / UNIT != (self.fuel - 1) / UNIT {
            self.ash += 1;
        }
        if self.fuel == 0 {
            self.banked = false;
            self.heat = 0;
        } else {
            self.heat = (self.heat + 1).min(HOT);
        }
    }
}
struct Hearth;
struct HearthBlock;
#[mod_api::horizon_part]
impl BlockPart for Hearth {}
#[mod_api::horizon_part]
impl BlockPart for HearthBlock {
    fn light_emission(&self, h: &dyn Host, e: &mut LightEmissionEvent) -> Option<u8> {
        Some(match e.state.property(&h.block_states(), "stage").ok()?? {
            "small" => 8,
            "roaring" => 15,
            "banked" => 3,
            _ => 0,
        })
    }
}
#[mod_api::horizon_part]
impl BlockEntityPart for Hearth {
    fn block_entity(&self, _: LevelSide, e: &mut BlockEntityEvent) -> Option<Compound> {
        (e.block == HEARTH).then(|| Fire::default().save())
    }
    fn block_entity_ticks(&self, _: &dyn Host, e: &mut BlockEntityTicksEvent) {
        e.ticks = true;
    }
    fn block_entity_tick(&self, h: &mut dyn ServerHost, e: &mut BlockEntityTickEvent) {
        let mut f = Fire::read(&e.entity.nbt);
        if f.fuel == 0 {
            *e.reply = BlockEntityTickReply::Unchanged;
            return;
        }
        let before = f.stage();
        let [x, y, z] = e.pos;
        let rain = h
            .level(&f.dimension)
            .and_then(|l| l.is_raining_at(h, [x, y + 1, z]))
            .unwrap_or(false);
        f.tick(rain);
        if before != f.stage() {
            let _ = h.set_block_property(e.pos, "stage", f.stage());
        }
        e.entity.nbt = f.save();
    }
    fn pre_remove_side_effects(
        &self,
        _: &mut dyn LevelRandomHost,
        e: &mut PreRemoveSideEffectsEvent,
    ) {
        let Some(k) = KEYS.get() else { return };
        let f = Fire::read(&e.entity.nbt);
        if let Some(stack) = bundling::bundle(k.bundle, f.groups) {
            e.drops.push(stack);
        }
        if let Some(key) = f.tinder.key(k) {
            e.drops.push(ItemStack::of(key));
        }
        for (key, mut n, cap) in [
            (k.wood, f.wood, 8),
            (k.bark, f.bark as i32, 1),
            (k.ash, f.ash, 64),
        ] {
            while n > 0 {
                e.drops
                    .push(ItemStack::new(key, n.min(cap) as u32).unwrap());
                n -= cap;
            }
        }
    }
}

fn climate(h: &dyn ServerHost, l: LevelRef, [x, y, z]: [i32; 3]) -> (&'static str, i32) {
    let above = [x, y + 1, z];
    if l.is_raining_at(h, above) == Some(true) {
        return ("潮湿（露天降水，请先遮雨）", 0);
    }
    let biome = l.biome_at(h, above).unwrap_or_default();
    if biome.contains("swamp")
        || [[1, 0], [-1, 0], [0, 1], [0, -1]].iter().any(|[dx, dz]| {
            [y, y - 1].iter().any(|&a| {
                l.block_state(h, [x + dx, a, z + dz])
                    .is_some_and(|s| s.block().id(h) == "minecraft:water")
            })
        })
    {
        return ("潮湿（沼泽或水边）", 1);
    }
    if l.can_see_sky(h, above) == Some(false) {
        return ("干燥（遮蔽）", 4);
    }
    if ["desert", "badlands", "savanna"]
        .iter()
        .any(|name| biome.contains(name))
    {
        return ("干燥（气候）", 4);
    }
    ("普通（露天）", 2)
}

fn place(
    h: &mut dyn ServerHost,
    p: PlayerRef,
    l: LevelRef,
    pos: [i32; 3],
    groups: u8,
) -> Option<bool> {
    let [x, y, z] = pos;
    let at = [x, y + 1, z];
    if !p.may_interact(h, at)?
        || !l.block_face_sturdy(h, pos, BlockFace::Up, SupportType::Full)?
        || l.block_state(h, at)?.block().id(h) != "minecraft:air"
    {
        let _ = p.action_bar(h, Text::literal("请放在平坦空地上"));
        return Some(false);
    }
    let initial = Fire {
        groups,
        wood: i32::from(groups == 0),
        dimension: p.dimension(h)?.to_string(),
        ..Default::default()
    };
    let block = h.block_state_id(&format!("{HEARTH}[stage={}]", initial.stage()))?;
    if l.set_block(h, at, block, BlockUpdateFlags::CLIENTS) != Ok(true) {
        return Some(false);
    }
    if h.block_entity(l, at)
        .and_then(|be| be.replace_data(h, initial.save()).ok())
        .is_none()
    {
        l.remove_block(h, at, false);
        return Some(false);
    }
    Some(true)
}

pub fn click(h: &mut dyn ServerHost, e: &RightClickBlockEvent) -> Option<()> {
    if e.click.hand != Hand::Main {
        return None;
    }
    let k = KEYS.get()?;
    let p = h.player(e.click.player)?;
    let l = p.level(h)?;
    let pos = e.click.pos;
    if p.is_spectator(h)? || !p.may_interact(h, pos)? {
        return None;
    }
    let state = l.block_state(h, pos)?;
    let held = e.click.stack.map(|s| s.item().id(h)).unwrap_or_default();
    let id = held.as_str();
    let sneak = p.entity().is_shift_key_down(h)?;
    let creative = p.is_creative(h)?;
    let living = LivingRef::new(p.entity());
    let mut consume = 0;
    let mut wear = false;
    let mut return_cord = false;
    let mut output = None;
    let mut pickup = None;
    let held_groups = match id {
        BUNDLE => bundling::groups(e.click.stack?),
        _ => 0,
    };
    let msg;
    if state.block() != k.block {
        if (id == WOOD || (held_groups > 0 && !sneak)) && e.click.hit.face == [0, 1, 0] {
            if !place(h, p, l, pos, held_groups)? {
                return Some(());
            }
            consume = 1;
            msg = if held_groups > 0 {
                "空手取 8 根 | 潜行空手收整捆 | 持 8 根柴火补一组"
            } else {
                "石片削棍 | 斧头劈棍 | 加火绒生火 | 每 8 根可扎捆"
            }
            .into();
        } else if sneak
            && id.ends_with("_axe")
            && h.block_in_tag(state.block(), "minecraft:logs") == Some(true)
        {
            if !l.remove_block(h, pos, false) {
                return Some(());
            }
            wear = true;
            output = Some((k.wood, 4));
            msg = "劈得4根柴火".into();
        } else if sneak && id == BUNDLE {
            return_cord = true;
            consume = 1;
            output = Some((k.wood, i32::from(held_groups) * 8));
            msg = "已解开柴火捆，收回纤维绳".into();
        } else {
            return None;
        }
    } else {
        let be = h.block_entity(l, pos)?;
        let mut f = Fire::read(&be.data(h)?);
        let before = f.stage();
        let (weather, speed) = climate(h, l, pos);
        let mut remove = false;
        let mut exhaustion = false;
        let wood_limit = if f.tinder == Tinder::None {
            bundling::CAPACITY
        } else {
            8
        };
        msg = if f.groups > 0 {
            if id.is_empty() && sneak {
                pickup = Some(bundling::bundle(k.bundle, f.groups)?);
                f.groups = 0;
                remove = true;
                "已收起柴火捆".into()
            } else if id.is_empty() {
                output = Some((k.wood, 8));
                f.groups -= 1;
                remove = f.groups == 0;
                return_cord = remove;
                if remove {
                    "已取完柴火，收回纤维绳".into()
                } else {
                    format!("剩余 {} 组柴火", f.groups)
                }
            } else if id == WOOD && e.click.stack?.count() == 8 && f.groups < bundling::MAX {
                consume = 8;
                f.groups += 1;
                format!("柴火 {}/4 组", f.groups)
            } else {
                format!("柴火 {}/4 组 | 持 8 根补柴，潜行空手收起", f.groups)
            }
        } else if f.fuel > 0 {
            if id == WOOD && f.fuel <= 7 * UNIT {
                f.fuel += UNIT;
                consume = 1;
            }
            if id.is_empty() && sneak && f.heat >= HOT {
                f.banked = !f.banked;
            }
            let label = if f.banked {
                "封火"
            } else if f.heat >= HOT {
                "旺火"
            } else {
                "微火"
            };
            format!(
                "{label} | 蓄热 {}% | 剩余 {}秒 | {weather} | 旺火时空手潜行切换封火",
                f.heat * 100 / HOT,
                f.fuel / if f.banked { 20 } else { 200 }
            )
        } else if f.ash > 0 {
            output = Some((k.ash, f.ash));
            remove = true;
            f.ash = 0;
            "已收取草木灰".into()
        } else if id == WOOD && f.wood < wood_limit {
            let n = if sneak {
                e.click.stack?.count() as i32
            } else {
                1
            };
            consume = n.min(wood_limit - f.wood);
            f.wood += consume;
            format!("柴火 {} 根 | 环境：{weather}", f.wood)
        } else if id == crate::tools::FIBER_CORD_ID && f.tie_bundle() {
            consume = 1;
            format!("已扎成 {} 组柴火 | 潜行空手收起", f.groups)
        } else if f.tinder == Tinder::None
            && f.wood > 0
            && (id.ends_with("_axe")
                || crate::tools::FLAKE_IDS.contains(&id)
                || crate::tools::KNIFE_IDS.contains(&id))
        {
            wear = true;
            let sticks = f.cut(id.ends_with("_axe"));
            if sticks > 0 {
                remove = f.wood == 0;
                output = Some((k.stick, sticks));
                format!("获得木棍 × {sticks}")
            } else {
                format!("削切 {}/3", f.cuts)
            }
        } else if matches!(id, NEST | FLUFF | PUNK | AMADOU)
            && f.tinder == Tinder::None
            && (1..=8).contains(&f.wood)
        {
            f.tinder = match id {
                FLUFF => Tinder::Fluff,
                PUNK => Tinder::Punk,
                AMADOU => Tinder::Amadou,
                _ => Tinder::Nest,
            };
            consume = 1;
            if f.tinder.sparks() {
                format!("主手黄铁矿、副手燧石，右键敲击 | 环境：{weather}")
            } else {
                format!("用手钻持续右键 | 环境：{weather}")
            }
        } else if id == BARK && f.tinder != Tinder::None && !f.bark {
            f.bark = true;
            consume = 1;
            "已加桦树皮，可抵消水边潮湿，露天降水仍需遮蔽".into()
        } else if matches!(id, DRILL | "civilization:pyrite") && f.tinder != Tinder::None {
            let spark = f.tinder.sparks();
            if speed == 0 {
                weather.into()
            } else if spark
                && (id == DRILL
                    || !living
                        .hand_item(h, Hand::Off)
                        .is_some_and(|s| s.item().id(h) == "minecraft:flint"))
            {
                "干朽木或阿玛杜需主手黄铁矿、副手燧石".into()
            } else if !spark && id != DRILL {
                "干草窝和香蒲绒需用手钻，接火星请用干朽木或阿玛杜".into()
            } else {
                exhaustion = !spark;
                let lit = if spark {
                    f.strike(speed)
                } else {
                    f.drill(speed)
                };
                if lit {
                    consume = i32::from(spark);
                    "微火已燃，可添柴养火".into()
                } else {
                    let action = if spark {
                        "敲击取火"
                    } else {
                        "钻木取火"
                    };
                    format!("{action} {}% | 环境：{weather}", f.drill * 100 / 40)
                }
            }
        } else if id.is_empty() && sneak {
            if f.bark {
                output = Some((k.bark, 1));
                f.bark = false;
            } else if let Some(key) = f.tinder.key(k) {
                output = Some((key, 1));
                f.tinder = Tinder::None;
                f.drill = 0;
            } else {
                output = Some((k.wood, f.wood.min(8)));
                f.wood = (f.wood - 8).max(0);
                remove = f.wood == 0;
            }
            "已取回材料".into()
        } else {
            format!(
                "柴火 {} 根 | 1–8 根加火绒，每 8 根可扎捆 | 环境：{weather}",
                f.wood
            )
        };
        be.replace_data(h, f.save()).ok()?;
        if remove {
            l.remove_block(h, pos, false);
        } else if before != f.stage() {
            let _ = h.set_block_property(pos, "stage", f.stage());
        }
        if exhaustion && !creative {
            p.add_exhaustion(h, 0.4);
        }
    }
    if !creative {
        if consume > 0 {
            let _ =
                living.set_hand_item(h, Hand::Main, e.click.stack?.clone().shrink(consume as u32));
        }
        if wear {
            let _ = living.hurt_and_break(h, EquipmentSlot::MainHand, 1);
        }
    }
    if let Some(stack) = pickup
        && p.give_stack(h, stack.clone()).is_err()
    {
        let _ = l.pop_resource(h, pos, stack);
    }
    if return_cord {
        let cord = ItemStack::of(k.cord);
        if p.give_stack(h, cord.clone()).is_err() {
            let _ = l.pop_resource(h, pos, cord);
        }
    }
    if let Some((key, mut n)) = output {
        let cap = if key == k.stick { 1 } else { 8 };
        while n > 0 {
            let stack = ItemStack::new(key, n.min(cap) as u32)?;
            if p.give_stack(h, stack.clone()).is_err() {
                let _ = l.pop_resource(h, pos, stack);
            }
            n -= cap;
        }
    }
    let _ = p.action_bar(h, Text::literal(msg));
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn lit(n: i32) -> Fire {
        let mut f = Fire {
            wood: n,
            tinder: Tinder::Nest,
            ..Default::default()
        };
        for _ in 0..19 {
            assert!(!f.drill(2));
        }
        assert!(f.drill(2));
        assert_eq!(f.stage(), "small");
        assert_eq!(f.wood, 0);
        assert_eq!(f.tinder, Tinder::None);
        f
    }
    #[test]
    fn cut_cost_and_yield() {
        let mut f = Fire {
            wood: 2,
            ..Default::default()
        };
        assert_eq!(f.cut(false), 0);
        assert_eq!(f.cut(false), 0);
        assert_eq!(f.wood, 2);
        assert_eq!(f.cut(false), 1);
        assert_eq!(f.cut(true), 2);
        assert_eq!(f.cut(true), 0);
        assert_eq!(f.wood, 0);
    }
    #[test]
    fn cold_start_requires_tinder_and_shelter_in_rain() {
        let mut f = Fire {
            wood: 1,
            ..Default::default()
        };
        assert!(!f.drill(4));
        f.tinder = Tinder::Nest;
        assert!(!f.drill(0));
        assert_eq!(f.drill, 0);
        for _ in 0..9 {
            assert!(!f.drill(4));
        }
        assert!(f.drill(4));
        assert!(!f.drill(4));
    }
    #[test]
    fn wild_tinder_routes_and_moisture() {
        for (tinder, steps) in [
            (Tinder::Nest, 20),
            (Tinder::Fluff, 10),
            (Tinder::Punk, 5),
            (Tinder::Amadou, 3),
        ] {
            let mut f = Fire {
                wood: 1,
                tinder,
                bark: true,
                ..Default::default()
            };
            assert_eq!(Fire::read(&f.save()), f);
            assert!(!f.strike(0) && !f.drill(0));
            for i in 1..=steps {
                let lit = if tinder.sparks() {
                    assert!(!f.drill(4));
                    f.strike(1)
                } else {
                    assert!(!f.strike(4));
                    f.drill(1)
                };
                assert_eq!(lit, i == steps);
            }
            assert_eq!(f.tinder, Tinder::None);
            assert!(!f.bark);
            assert_eq!(f.stage(), "small");
        }
    }
    #[test]
    fn burn_and_ash() {
        let mut f = lit(8);
        for i in 1..=8 * 105 * 20 {
            f.tick(false);
            assert_eq!(f.ash, i / (105 * 20));
        }
        assert_eq!(f.stage(), "ash");
        f.tick(false);
        assert_eq!(f.ash, 8);
        let mut wet = lit(1);
        for _ in 0..525 {
            wet.tick(true);
        }
        assert_eq!(wet.stage(), "ash");
    }
    #[test]
    fn bank_and_restore() {
        let mut f = lit(8);
        for _ in 1..HOT {
            f.tick(false)
        }
        assert_eq!(f.stage(), "small");
        f.tick(false);
        assert_eq!(f.stage(), "roaring");
        f.banked = true;
        f.dimension = "minecraft:overworld".into();
        for _ in 0..2 * 3600 * 20 {
            f.tick(false)
        }
        assert_eq!(f.stage(), "banked");
        let mut restored = Fire::read(&f.save());
        assert_eq!(restored, f);
        restored.banked = false;
        assert_eq!(restored.stage(), "roaring");
        assert_eq!(restored.fuel, 75 * 200);
    }
    #[test]
    fn pile_stages_round_trip() {
        for n in 1..=i32::from(bundling::MAX) {
            let mut f = Fire {
                wood: 8 * n,
                ..Default::default()
            };
            assert!(f.tie_bundle());
            let saved = Fire::read(&f.save());
            assert_eq!(saved.groups, n as u8);
            assert_eq!(saved.stage(), PILES[n as usize - 1]);
            let bands = pile_shapes(saved.stage());
            assert_eq!(bands[0][1], 0.);
            assert!(bands.windows(2).all(|pair| pair[0][4] == pair[1][1]));
        }
    }
    #[test]
    fn bundle_accounting() {
        let mut f = Fire {
            wood: 15,
            ..Default::default()
        };
        assert!(!f.tie_bundle());
        f.wood += 1;
        assert!(f.tie_bundle());
        assert_eq!(f.wood, 0);
        assert!(!f.tie_bundle());
        let mut excess = Fire {
            wood: 40,
            ..Default::default()
        };
        assert!(!excess.tie_bundle());
    }
    #[test]
    fn limits() {
        for name in [
            "oak_log",
            "stripped_birch_wood",
            "warped_stem",
            "crimson_hyphae",
            "bamboo_block",
        ] {
            assert_eq!(stack_limit(&format!("minecraft:{name}")), Some(1));
        }
        assert_eq!(stack_limit(STICK), Some(1));
        assert_eq!(stack_limit("minecraft:mushroom_stem"), None);
        assert_eq!(stack_limit("minecraft:oak_planks"), None);
    }
}
