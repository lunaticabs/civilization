//! Four ash pockets, four reusable corner spits and two places on one griddle.
//! Coordinates are shared between picking, particles and the client renderer.
use super::*;
use crate::forage;
use std::borrow::Cow;

pub const SPIT: &str = "civilization:roasting_spit";
pub const STONE: &str = "civilization:griddle";
pub const BURNT: &str = "civilization:burnt_food";
pub const CONE: &str = "civilization:empty_pine_cone";
const ASH_BED: u8 = 1;
const SKEWER: u8 = 2;
const PLATE: u8 = 4;
const NORMAL: i32 = 4;
const GRACE: i32 = 20 * 20 * NORMAL;

#[derive(Clone, Copy, Debug, PartialEq)]
struct CookingRecipe {
    raw: &'static str,
    methods: u8,
    done: i32,
}
const fn food(raw: &'static str, methods: u8, seconds: i32) -> CookingRecipe {
    CookingRecipe {
        raw,
        methods,
        done: seconds * 20 * NORMAL,
    }
}
// Save by item name so reordering or adding recipes doesn't invalidate old meals.
const RECIPES: &[CookingRecipe] = &[
    food("civilization:cattail_rhizome", ASH_BED | PLATE, 16),
    food("civilization:wild_yam", ASH_BED, 24),
    food("civilization:wild_taro", ASH_BED, 30),
    food("civilization:river_clam", ASH_BED | PLATE, 12),
    food("civilization:wood_mushroom", SKEWER | PLATE, 10),
    food("civilization:wood_grub", ASH_BED | PLATE, 6),
    food("civilization:hazelnut", ASH_BED | PLATE, 9),
    food("civilization:pine_cone", ASH_BED, 14),
    food("minecraft:porkchop", SKEWER | PLATE, 18),
    food("minecraft:beef", SKEWER | PLATE, 18),
    food("minecraft:mutton", SKEWER | PLATE, 17),
    food("minecraft:chicken", SKEWER | PLATE, 22),
    food("minecraft:rabbit", SKEWER | PLATE, 16),
    food("minecraft:cod", SKEWER | PLATE, 13),
    food("minecraft:salmon", SKEWER | PLATE, 14),
];
fn recipe(id: &str) -> Option<CookingRecipe> {
    RECIPES.iter().copied().find(|r| r.raw == id)
}

fn cooked_id(raw: &str) -> Cow<'static, str> {
    forage::cooked(raw)
        .map(Cow::Borrowed)
        .unwrap_or_else(|| Cow::Owned(raw.replace("minecraft:", "minecraft:cooked_")))
}

impl Keys {
    pub(super) fn kitchen_item(&self, id: &str) -> Option<ItemKey> {
        match id {
            SPIT => Some(self.spit),
            STONE => Some(self.griddle),
            BURNT => Some(self.burnt),
            _ => forage::raw_key(id),
        }
    }
}

pub(crate) fn journal(mut add: impl FnMut(&str, &str, Option<&str>, &'static str, u32)) {
    for r in RECIPES {
        let output = cooked_id(r.raw);
        for (method, note, tool) in [
            (ASH_BED, "ash", None),
            (SKEWER, "spit", Some(SPIT)),
            (PLATE, "plate", Some(STONE)),
        ] {
            if r.methods & method != 0 {
                add(r.raw, &output, tool, note, (r.done / (20 * NORMAL)) as u32);
            }
        }
    }
}

pub(crate) fn recipe_hint(id: &str, e: &mut ItemTooltipEvent) {
    let Some(r) = recipe(id).or_else(|| {
        RECIPES
            .iter()
            .copied()
            .find(|r| forage::cooked(r.raw) == Some(id))
    }) else {
        return;
    };
    let key = match r.methods {
        ASH_BED => "tooltip.civilization.ash",
        m if m == ASH_BED | PLATE => "tooltip.civilization.ash_plate",
        m if m == SKEWER | PLATE => "tooltip.civilization.spit_plate",
        _ => return,
    };
    let raw = crate::lang::item_name(r.raw);
    e.lines.push((Text::translate(key, vec![raw]), 0xffaaaaaa));
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Meal {
    recipe: CookingRecipe,
    progress: i32,
    yield_count: u32,
}
impl Meal {
    fn ready(self) -> bool {
        self.progress >= self.recipe.done
    }
    fn burnt(self) -> bool {
        self.progress >= self.recipe.done + GRACE
    }
    fn returns_cone(self) -> bool {
        self.recipe.raw == "civilization:pine_cone" && self.ready() && !self.burnt()
    }
    fn stack(self, key: impl Fn(&str) -> Option<ItemKey>) -> Option<ItemStack> {
        if self.burnt() {
            return Some(ItemStack::of(key(BURNT)?));
        }
        let (key, n) = if self.ready() {
            (key(&cooked_id(self.recipe.raw))?, self.yield_count)
        } else {
            (key(self.recipe.raw)?, 1)
        };
        ItemStack::new(key, n)
    }
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Kitchen {
    spits: u8,
    plate: bool,
    meals: [Option<Meal>; 10],
}

fn method(i: usize) -> u8 {
    match i {
        0..=3 => ASH_BED,
        4..=7 => SKEWER,
        _ => PLATE,
    }
}
fn label(i: usize) -> Text {
    tr(match method(i) {
        ASH_BED => "journal.civilization.demo.ash",
        SKEWER => "journal.civilization.demo.spit",
        _ => "journal.civilization.demo.plate",
    })
}
type Point = [f32; 3];
pub(crate) fn point(i: usize) -> Point {
    let a = if i & 1 == 0 { -1. } else { 1. };
    let b = if i & 2 == 0 { -1. } else { 1. };
    match method(i) {
        ASH_BED => [0.5 + a * 0.411, 0.14, 0.43 + b * 0.17],
        SKEWER => [0.5 + a * 0.342, 0.69, 0.5 + b * 0.342],
        _ => [0.5 + a * 0.148, 0.335, 0.937],
    }
}
fn nearest(hit: Point, test: impl Fn(usize) -> bool) -> Option<usize> {
    let distance = |i| {
        let p = point(i);
        (0..3).map(|j| (hit[j] - p[j]).powi(2)).sum::<f32>()
    };
    (0..10)
        .filter(|&i| test(i))
        .min_by(|&a, &b| distance(a).total_cmp(&distance(b)))
}
pub(super) fn outline(boxes: &mut Vec<[f64; 6]>, rack: u8) {
    for i in 4..8 {
        if rack & (1 << (i - 4)) != 0 {
            let [x, _, z] = point(i).map(f64::from);
            boxes.push([x - 0.123, 0.2, z - 0.123, x + 0.123, 0.945, z + 0.123]);
        }
    }
    if rack & 16 != 0 {
        boxes.push([0.16, 0., 0.775, 0.84, 0.412, 1.]);
    }
}
fn speed(stage: &str, i: usize) -> i32 {
    match stage {
        "small" => 2,
        "roaring" if method(i) == SKEWER => 7,
        "roaring" => 5,
        "coals" => NORMAL,
        "banked" | "hot_ash" if method(i) == ASH_BED => 2,
        _ => 0,
    }
}
impl Kitchen {
    fn active(&self, i: usize) -> bool {
        match method(i) {
            SKEWER => self.spits & (1 << (i - 4)) != 0,
            PLATE => self.plate,
            _ => true,
        }
    }
    pub(super) fn rack(&self) -> u8 {
        self.spits | ((self.plate as u8) << 4)
    }
    pub(super) fn visual(&self) -> [u8; 10] {
        self.meals.map(|slot| match slot {
            None => 0,
            Some(m) if m.burnt() => 4,
            Some(m) if m.ready() => 3,
            Some(m) if m.progress >= m.recipe.done / 2 => 2,
            _ => 1,
        })
    }
    pub(super) fn empty(&self) -> bool {
        !self.plate && self.spits == 0 && self.meals.iter().all(Option::is_none)
    }
    pub(super) fn save(&self, data: &mut Compound, visual: bool) {
        // Clients merge update tags, so removing the last meal or tool must
        // send an empty list and zeroes for the rack. Saves can omit them.
        if !visual && self.empty() {
            return;
        }
        data.insert("spits".into(), Tag::Int(self.spits.into()));
        data.insert("griddle".into(), Tag::Int(self.plate as i32));
        let mut meals = Vec::new();
        for (i, slot) in self.meals.iter().enumerate() {
            let Some(m) = *slot else { continue };
            // Only invalidate the client mesh at visible changes.
            let progress = if visual && !m.burnt() {
                if m.ready() {
                    m.recipe.done
                } else if m.progress >= m.recipe.done / 2 {
                    m.recipe.done / 2
                } else {
                    0
                }
            } else {
                m.progress
            };
            meals.push(Tag::compound([
                ("slot", Tag::Int(i as i32)),
                ("raw", Tag::String(m.recipe.raw.into())),
                ("progress", Tag::Int(progress)),
                ("yield", Tag::Int(m.yield_count as i32)),
            ]));
        }
        data.insert("meals".into(), Tag::List(meals));
    }
    pub(super) fn read(data: &Compound) -> Self {
        let mut k = Self::default();
        if let Some(Tag::Int(n)) = data.get(&"spits".into()) {
            k.spits = (*n & 15) as u8;
        }
        k.plate = matches!(data.get(&"griddle".into()), Some(Tag::Int(1)));
        if let Some(Tag::List(entries)) = data.get(&"meals".into()) {
            for entry in entries {
                let Tag::Compound(row) = entry else { continue };
                let (Some(Tag::Int(i)), Some(Tag::String(id)), Some(Tag::Int(progress))) = (
                    row.get(&"slot".into()),
                    row.get(&"raw".into()),
                    row.get(&"progress".into()),
                ) else {
                    continue;
                };
                let i = *i as usize;
                let Some(r) = recipe(&id.to_string_lossy()) else {
                    continue;
                };
                if i >= 10 || !k.active(i) || r.methods & method(i) == 0 {
                    continue;
                }
                let double = r.raw == "civilization:pine_cone"
                    && matches!(row.get(&"yield".into()), Some(Tag::Int(2)));
                k.meals[i] = Some(Meal {
                    recipe: r,
                    progress: (*progress).clamp(0, r.done + GRACE),
                    yield_count: 1 + double as u32,
                });
            }
        }
        k
    }
    pub(super) fn drops(&self, k: &Keys, out: &mut Vec<ItemStack>) {
        if self.spits != 0 {
            out.push(ItemStack::new(k.spit, self.spits.count_ones()).unwrap());
        }
        if self.plate {
            out.push(ItemStack::of(k.griddle));
        }
        for m in self.meals.iter().flatten() {
            if let Some(stack) = m.stack(|id| k.kitchen_item(id)) {
                out.push(stack);
                if m.returns_cone() {
                    out.push(ItemStack::of(k.cone));
                }
            }
        }
    }
    pub(super) fn tick(&mut self, stage: &str) -> u16 {
        let mut finished = 0;
        for (i, slot) in self.meals.iter_mut().enumerate() {
            let Some(m) = slot else { continue };
            let ready = m.ready();
            let cap = if matches!(stage, "banked" | "hot_ash") {
                m.recipe.done
            } else {
                m.recipe.done + GRACE
            };
            if m.progress < cap {
                m.progress = (m.progress + speed(stage, i)).min(cap);
            }
            if !ready && m.ready() {
                finished |= 1 << i;
            }
        }
        finished
    }
    pub(super) fn effects(
        &self,
        h: &mut dyn ServerHost,
        l: LevelRef,
        pos: [i32; 3],
        stage: &str,
        finished: u16,
        k: &Keys,
    ) {
        if self.empty() {
            return;
        }
        let time = l.game_time(h).unwrap_or_default();
        for (i, slot) in self.meals.iter().enumerate() {
            let Some(m) = slot else { continue };
            let just_done = finished & (1 << i) != 0;
            if just_done
                || (m.ready()
                    && !m.burnt()
                    && speed(stage, i) > 0
                    && (time + i as i64 * 7) % 46 == 0)
            {
                let p = point(i);
                let mut at = std::array::from_fn(|j| pos[j] as f64 + p[j] as f64);
                at[1] += 0.09;
                let _ = l.send_particles(
                    h,
                    &ParticleOptions::simple(k.steam),
                    None,
                    at,
                    [0., 0.022, 0.],
                    1.,
                    0,
                );
                if just_done {
                    let _ = l.play_sound(
                        h,
                        "minecraft:block.fire.extinguish",
                        at,
                        SoundSource::Blocks,
                        0.22,
                        1.75,
                    );
                }
            }
        }
    }
    fn available(&self, hit: Point, r: CookingRecipe) -> Option<usize> {
        nearest(hit, |i| {
            self.active(i) && method(i) & r.methods != 0 && self.meals[i].is_none()
        })
    }
}

pub(super) struct Action {
    pub message: Text,
    pub consume: i32,
    pub pickup: Option<ItemStack>,
    pub empty_cone: bool,
    pub cooked_by: Option<&'static str>,
}
impl Action {
    fn say(message: Text) -> Self {
        Self {
            message,
            consume: 0,
            pickup: None,
            empty_cone: false,
            cooked_by: None,
        }
    }
    fn put(message: Text) -> Self {
        Self {
            consume: 1,
            ..Self::say(message)
        }
    }
    // Cold ash and sneak-clicks can also yield a finished meal.
    fn meal(message: Text, stack: ItemStack, meal: Meal, slot: usize) -> Self {
        let mut action = Self::take(message, stack);
        action.empty_cone = meal.returns_cone();
        if meal.ready() && !meal.burnt() {
            action.cooked_by = Some(match method(slot) {
                ASH_BED => "ash",
                SKEWER => "spit",
                _ => "plate",
            });
        }
        action
    }
    fn take(message: Text, stack: ItemStack) -> Self {
        Self {
            pickup: Some(stack),
            ..Self::say(message)
        }
    }
}

impl Fire {
    pub(super) fn cook(
        &mut self,
        key: impl Fn(&str) -> Option<ItemKey>,
        id: &str,
        hit: Point,
        sneak: bool,
        double: bool,
    ) -> Option<Action> {
        let stage = self.stage();
        let kitchen = &mut self.kitchen;
        if id == SPIT || id == STONE {
            if matches!(stage, "ash" | "hot_ash" | "banked") {
                return Some(Action::say(tr("action.civilization.cook.install")));
            }
            if id == SPIT {
                let Some(i) = nearest(hit, |i| method(i) == SKEWER && !kitchen.active(i)) else {
                    return Some(Action::say(tr("action.civilization.cook.spits_full")));
                };
                kitchen.spits |= 1 << (i - 4);
                return Some(Action::put(tr("action.civilization.cook.spit_placed")));
            }
            if kitchen.plate {
                return Some(Action::say(tr("action.civilization.cook.griddle_full")));
            }
            kitchen.plate = true;
            return Some(Action::put(tr("action.civilization.cook.griddle_placed")));
        }
        if let Some(r) = recipe(id) {
            if !matches!(stage, "small" | "roaring" | "coals") {
                return Some(Action::say(match stage {
                    "banked" => tr("action.civilization.cook.banked"),
                    "hot_ash" => tr("action.civilization.cook.hot_ash"),
                    _ => tr("action.civilization.cook.unlit"),
                }));
            }
            let Some(i) = kitchen.available(hit, r) else {
                return Some(Action::say(if r.methods & SKEWER != 0 {
                    tr("action.civilization.cook.need_spit")
                } else if r.methods & PLATE != 0 {
                    tr("action.civilization.cook.need_ash")
                } else {
                    tr("action.civilization.cook.ash_full")
                }));
            };
            kitchen.meals[i] = Some(Meal {
                recipe: r,
                progress: 0,
                yield_count: 1 + u32::from(double && id == "civilization:pine_cone"),
            });
            let rate = 20 * speed(stage, i);
            return Some(Action::put(Text::translate(
                "action.civilization.cook.start",
                vec![label(i), number((r.done + rate - 1) / rate)],
            )));
        }
        if !id.is_empty() || kitchen.empty() {
            return None;
        }
        let rim = (hit[0] - 0.5).abs().max((hit[2] - 0.5).abs()) > 0.205;
        let cold = stage == "ash";
        if sneak && !rim && self.fuel > 0 && self.heat >= HOT {
            return None;
        }
        if sneak || cold {
            let target = nearest(hit, |i| {
                kitchen.meals[i].is_some()
                    || (i >= 4
                        && kitchen.active(i)
                        && (i < 8 || kitchen.meals[8..].iter().all(Option::is_none)))
            })?;
            if let Some(m) = kitchen.meals[target] {
                let stack = m.stack(key)?;
                kitchen.meals[target] = None;
                return Some(Action::meal(
                    if m.burnt() {
                        tr("action.civilization.cook.take_burnt")
                    } else if m.ready() {
                        tr("action.civilization.cook.take_done")
                    } else {
                        tr("action.civilization.cook.take_raw")
                    },
                    stack,
                    m,
                    target,
                ));
            }
            if target < 8 {
                kitchen.spits &= !(1 << (target - 4));
                return Some(Action::take(
                    tr("action.civilization.cook.take_spit"),
                    ItemStack::of(key(SPIT)?),
                ));
            }
            kitchen.plate = false;
            return Some(Action::take(
                tr("action.civilization.cook.take_griddle"),
                ItemStack::of(key(STONE)?),
            ));
        }
        let ready = nearest(hit, |i| kitchen.meals[i].is_some_and(Meal::ready));
        let closest = nearest(hit, |i| kitchen.meals[i].is_some());
        if let Some(i) = if rim { closest } else { ready.or(closest) } {
            let m = kitchen.meals[i]?;
            if m.ready() {
                let stack = m.stack(key)?;
                kitchen.meals[i] = None;
                return Some(Action::meal(
                    if m.burnt() {
                        tr("action.civilization.cook.burnt")
                    } else {
                        tr("action.civilization.cook.ready")
                    },
                    stack,
                    m,
                    i,
                ));
            }
            let state = if speed(stage, i) == 0 {
                tr("action.civilization.cook.paused")
            } else {
                tr("action.civilization.cook.heating")
            };
            return Some(Action::say(Text::translate(
                "action.civilization.cook.progress",
                vec![label(i), state, number(m.progress * 100 / m.recipe.done)],
            )));
        }
        None
    }
}

fn model_id(name: &str) -> Identifier {
    Identifier::parse(&format!("civilization:block/hearth_{name}")).unwrap()
}
pub fn models(e: &mut StandaloneModelsEvent) {
    for name in RECIPES
        .iter()
        .filter_map(|r| r.raw.strip_prefix("minecraft:"))
    {
        e.models.push(model_id(name).to_string());
        e.models
            .push(model_id(&format!("cooked_{name}")).to_string());
    }
    e.models.push(model_id("open_cone").to_string());
}

pub(super) fn draw(h: &dyn ClientHost, e: &mut BlockEntitySubmitEvent) {
    draw_kitchen(h, e, &Kitchen::read(&e.entity.nbt), 0., 0.);
}

// Leave the end of the heating step for the steam cue. The counter,
// food model and particles all use this same timeline.
pub(crate) fn preview_progress(step: usize, phase: f32) -> f32 {
    match step {
        0 | 1 => 0.,
        2 => (phase / 0.8).min(1.),
        _ => 1.,
    }
}

// Reuse the world renderer with an ephemeral meal. The offsets animate
// placement and retrieval only in the journal's isolated scene.
pub(crate) fn preview(
    h: &dyn ClientHost,
    e: &mut BlockEntitySubmitEvent,
    slot: usize,
    raw: &str,
    step: usize,
    t: f32,
) {
    let Some(r) = recipe(raw) else { return };
    let mut kitchen = Kitchen::default();
    match method(slot) {
        SKEWER => kitchen.spits = 1 << (slot - 4),
        PLATE => kitchen.plate = true,
        _ => {}
    }
    if step > 0 {
        let progress = (r.done as f32 * preview_progress(step, t)) as i32;
        kitchen.meals[slot] = Some(Meal {
            recipe: r,
            progress,
            yield_count: 1,
        });
    }
    let drop = if step == 0 {
        0.20 * (1. - (t * 2.).min(1.).powi(2))
    } else {
        0.
    };
    let lift = match step {
        1 => 0.32 * (1. - (t * 1.8).min(1.).powi(2)),
        3 => 0.34 * ((t - 0.18) * 2.).clamp(0., 1.),
        _ => 0.,
    };
    draw_kitchen(h, e, &kitchen, drop, lift);
}
fn draw_kitchen(
    h: &dyn ClientHost,
    e: &mut BlockEntitySubmitEvent,
    kitchen: &Kitchen,
    drop: f32,
    lift: f32,
) {
    let Some(k) = KEYS.get() else { return };
    if kitchen.empty() {
        return;
    }
    let d = &mut *e.draw;
    let saved_light = d.light();
    if let Some(stage) = e.state.property(&h.block_states(), "stage").ok().flatten() {
        let glow = u32::from(fire_light(stage)) * 16;
        d.set_light((saved_light & 0xff) | (glow.max((saved_light >> 8) & 255) << 8));
    }
    let item = |d: &mut dyn BlockEntityDrawContext, key| {
        d.item(&ItemStack::of(key), ItemDisplayContext::None, None, 0);
    };
    if kitchen.plate {
        d.push();
        d.translate([0.5, 0.235 + drop, 0.937]);
        d.scale([0.715; 3]);
        item(d, k.griddle);
        d.pop();
    }
    for (i, slot) in kitchen.meals.iter().enumerate() {
        let p = point(i);
        let yaw = if i & 1 == 0 { -28. } else { 28. };
        if method(i) == SKEWER && kitchen.active(i) {
            // The spindle passes through the centre of its food, foot at the outer corner.
            d.push();
            d.translate([p[0], p[1] + drop, p[2]]);
            d.rotate_about(
                [0., 1., 0.],
                if i & 2 == 0 {
                    if i & 1 == 0 { 45. } else { -45. }
                } else if i & 1 == 0 {
                    135.
                } else {
                    -135.
                },
                [0.; 3],
            );
            d.rotate_about([1., 0., 0.], 14., [0.; 3]);
            d.translate([0., -0.218, 0.]);
            d.scale([1.13, 0.99, 1.13]);
            item(d, k.spit);
            d.pop();
        }
        let Some(m) = *slot else { continue };
        let Some(stack) = m.stack(|id| k.kitchen_item(id)) else {
            continue;
        };
        let raw = m.recipe.raw;
        let meat = raw.strip_prefix("minecraft:");
        let size = match method(i) {
            SKEWER if meat.is_some() => 0.48,
            SKEWER => 0.425,
            PLATE => 0.313,
            _ => 0.345,
        };
        d.push();
        d.translate([p[0], p[1] + lift, p[2]]);
        d.rotate_about(
            [0., 1., 0.],
            if method(i) == PLATE { -7. } else { yaw },
            [0.; 3],
        );
        if meat.is_some() {
            if method(i) == PLATE {
                d.rotate_about([1., 0., 0.], 90., [0.; 3]);
            } else {
                d.rotate_about([0., 0., 1.], if i & 1 == 0 { 14. } else { -14. }, [0.; 3]);
            }
        }
        if raw == "civilization:pine_cone" {
            d.rotate_about([0., 0., 1.], 65., [0.; 3]);
        }
        d.scale([size; 3]);
        let model = if m.burnt() {
            None
        } else if let Some(name) = meat {
            Some(if m.ready() {
                model_id(&format!("cooked_{name}"))
            } else {
                model_id(name)
            })
        } else if m.ready() && raw == "civilization:pine_cone" {
            Some(model_id("open_cone"))
        } else {
            None
        };
        let mut drawn = false;
        if let Some(id) = model
            && let Ok(model) = h.render_assets().model(&id)
        {
            d.push();
            d.translate([-0.5; 3]);
            drawn = d.model(model, 0xffffffff).is_ok();
            d.pop();
        }
        if !drawn {
            let tint = if !m.ready() && m.progress >= m.recipe.done / 2 {
                0xffe6b893
            } else {
                0xffffffff
            };
            d.item_tinted(&stack, ItemDisplayContext::None, None, 0, tint);
        }
        d.pop();
    }
    d.set_light(saved_light);
    d.keep();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hearth::tests::lit;

    // Aim from the world, independently of point(). A mirrored layout
    // would relocate saved meals on reload.
    const HITS: [Point; 10] = [
        [0.1, 0.1, 0.25],
        [0.9, 0.1, 0.25],
        [0.1, 0.1, 0.6],
        [0.9, 0.1, 0.6],
        [0.1, 0.7, 0.1],
        [0.9, 0.7, 0.1],
        [0.1, 0.7, 0.9],
        [0.9, 0.7, 0.9],
        [0.35, 0.3, 0.9],
        [0.65, 0.3, 0.9],
    ];

    fn full() -> Kitchen {
        Kitchen {
            spits: 15,
            plate: true,
            ..Kitchen::default()
        }
    }
    fn meal(raw: &str) -> Meal {
        Meal {
            recipe: recipe(raw).unwrap_or_else(|| panic!("missing recipe for {raw}")),
            progress: 0,
            yield_count: 1,
        }
    }

    // Player-visible contract from docs/hearth-cooking.md. Each slot represents
    // one cooking method (ash, spit, griddle), independent of recipe order.
    const MENU: &[(&str, u32, &[usize])] = &[
        ("civilization:cattail_rhizome", 16, &[0, 8]),
        ("civilization:wild_yam", 24, &[0]),
        ("civilization:wild_taro", 30, &[0]),
        ("civilization:river_clam", 12, &[0, 8]),
        ("civilization:wood_mushroom", 10, &[4, 8]),
        ("civilization:wood_grub", 6, &[0, 8]),
        ("civilization:hazelnut", 9, &[0, 8]),
        ("civilization:pine_cone", 14, &[0]),
        ("minecraft:porkchop", 18, &[4, 8]),
        ("minecraft:beef", 18, &[4, 8]),
        ("minecraft:mutton", 17, &[4, 8]),
        ("minecraft:chicken", 22, &[4, 8]),
        ("minecraft:rabbit", 16, &[4, 8]),
        ("minecraft:cod", 13, &[4, 8]),
        ("minecraft:salmon", 14, &[4, 8]),
    ];

    #[test]
    fn each_food_can_only_be_placed_at_its_supported_stations() {
        assert_eq!(RECIPES.len(), MENU.len());
        let kitchen = full();
        for &(raw, _, slots) in MENU {
            for i in [0, 4, 8] {
                assert_eq!(
                    kitchen.available(point(i), meal(raw).recipe) == Some(i),
                    slots.contains(&i),
                    "{raw} at slot {i}"
                );
            }
        }
        assert!(recipe("civilization:roasted_clam").is_none());
        assert!(recipe("minecraft:cooked_salmon").is_none());
    }

    #[test]
    fn journal_times_use_seconds_on_coals_for_each_supported_method() {
        let lang = crate::lang::tests::Language::load("en_us");
        let mut methods = std::collections::BTreeMap::new();
        journal(|raw, _, _, action, seconds| {
            methods.insert((raw.to_owned(), action), seconds);
        });
        for &(raw, seconds, slots) in MENU {
            for (slot, action) in [(0, "ash"), (4, "spit"), (8, "plate")] {
                assert_eq!(
                    methods.remove(&(raw.to_owned(), action)),
                    slots.contains(&slot).then_some(seconds),
                    "{raw} on {action}"
                );
                if slots.contains(&slot) {
                    let mut fire = Fire {
                        kitchen: full(),
                        fuel: UNIT,
                        heat: STEADY,
                        ..Fire::default()
                    };
                    let start = fire.cook(|_| None, raw, point(slot), false, false).unwrap();
                    let label = tr(&format!("journal.civilization.demo.{action}"));
                    let hint = Text::translate(
                        "action.civilization.cook.start",
                        vec![label, number(seconds)],
                    );
                    assert_eq!(
                        start.message.render(&lang),
                        hint.render(&lang),
                        "{raw} on {action}"
                    );
                }
            }
        }
        assert!(methods.is_empty());
    }

    #[test]
    fn raw_and_cooked_food_point_to_the_same_cooking_instructions() {
        let w = crate::test_world::TestWorld::new(1);
        let lang = crate::lang::tests::Language::load("en_us");
        for (raw, cooked, hint) in [
            (
                "civilization:wild_yam",
                "civilization:roasted_wild_yam",
                "ash",
            ),
            (
                "civilization:river_clam",
                "civilization:roasted_clam",
                "ash_plate",
            ),
            (
                "civilization:wood_mushroom",
                "civilization:roasted_mushroom",
                "spit_plate",
            ),
        ] {
            let expected = Text::translate(
                format!("tooltip.civilization.{hint}"),
                vec![crate::lang::item_name(raw)],
            );
            for id in [raw, cooked] {
                let stack = ItemStack::of(w.key(id));
                let mut lines = vec![];
                recipe_hint(
                    id,
                    &mut ItemTooltipEvent {
                        player: crate::test_world::ALICE,
                        player_entity_id: 1,
                        stack: &stack,
                        display: &TooltipDisplay::for_stack(&stack),
                        advanced: false,
                        creative: false,
                        lines: &mut lines,
                    },
                );
                assert_eq!(lines.len(), 1);
                assert_eq!(lines[0].0.render(&lang), expected.render(&lang), "{id}");
            }
        }
    }

    #[test]
    fn coals_signal_completion_once_and_burn_the_meal_twenty_seconds_later() {
        let keys = crate::test_world::register(resolve_keys);
        for &(raw, seconds, slots) in MENU {
            for &i in slots {
                let mut k = full();
                k.meals[i] = Some(meal(raw));
                for tick in 1..seconds * 20 {
                    assert_eq!(k.tick("coals"), 0, "{raw} at {i}, tick {tick}");
                }
                assert!(!k.meals[i].unwrap().ready(), "{raw} at {i}");
                assert_eq!(k.tick("coals"), 1 << i, "{raw} at {i}");
                assert!(k.meals[i].unwrap().ready(), "{raw} at {i}");
                for _ in 1..20 * 20 {
                    assert_eq!(k.tick("coals"), 0, "{raw} at {i}");
                }
                assert!(!k.meals[i].unwrap().burnt(), "{raw} at {i}");
                assert_eq!(k.tick("coals"), 0, "{raw} at {i}");
                assert!(k.meals[i].unwrap().burnt(), "{raw} at {i}");
                let burnt = k.meals[i];
                assert_eq!(k.tick("coals"), 0);
                assert_eq!(k.meals[i], burnt, "{raw} kept cooking after burning");
                let mut drops = vec![];
                k.drops(&keys, &mut drops);
                assert!(drops.contains(&ItemStack::of(keys.burnt)));
            }
        }
    }

    #[test]
    fn only_a_finished_unburnt_meal_credits_its_actual_cooking_method() {
        let (_, [clam, roasted, pork, cooked, burnt]) = crate::test_items([
            "civilization:river_clam",
            "civilization:roasted_clam",
            "minecraft:porkchop",
            "minecraft:cooked_porkchop",
            BURNT,
        ]);
        for (i, method, raw, seconds, start, done) in [
            (0, "ash", "civilization:river_clam", 12, clam, roasted),
            (4, "spit", "minecraft:porkchop", 18, pork, cooked),
            (8, "plate", "minecraft:porkchop", 18, pork, cooked),
        ] {
            let mut k = full();
            k.meals[i] = Some(meal(raw));
            let credit = |k: &Kitchen, key| {
                Action::meal(
                    Text::literal(""),
                    ItemStack::of(key),
                    k.meals[i].unwrap(),
                    i,
                )
                .cooked_by
            };
            assert_eq!(credit(&k, start), None, "{method} raw");
            for _ in 0..seconds * 20 {
                k.tick("coals");
            }
            assert_eq!(credit(&k, done), Some(method));
            for _ in 0..20 * 20 {
                k.tick("coals");
            }
            assert_eq!(credit(&k, burnt), None, "{method} burnt");
        }
    }

    #[test]
    fn only_a_finished_pine_cone_returns_an_empty_shell() {
        use crate::test_world::{ALICE, CAMP, TestWorld};
        for (raw, ticks, shells) in [
            ("civilization:river_clam", 240, 0),
            ("civilization:pine_cone", 279, 0),
            ("civilization:pine_cone", 280, 1),
            ("civilization:pine_cone", 680, 0),
        ] {
            let mut w = TestWorld::new(1);
            w.join(ALICE);
            w.hearth(CAMP, 4);
            w.ignite(ALICE, CAMP);
            w.advance(1500);
            w.give(ALICE, 0, raw, 1);
            assert!(w.cook(ALICE, CAMP, 0, 0, false));
            w.advance(ticks);
            assert!(w.cook(ALICE, CAMP, 0, 0, true));
            assert_eq!(w.count(ALICE, CONE), shells, "{raw} at {ticks} ticks");
        }
    }

    #[test]
    fn client_updates_show_a_half_roasted_clam_while_disk_data_keeps_exact_progress() {
        let mut kitchen = Kitchen::default();
        kitchen.meals[0] = Some(meal("civilization:river_clam"));
        // A clam needs 240 ticks on coals. The client sees only stage changes.
        for tick in 1..=640 {
            kitchen.tick("coals");
            if !matches!(tick, 119 | 120 | 121 | 239 | 240 | 639 | 640) {
                continue;
            }
            let mut display = Compound::default();
            kitchen.save(&mut display, true);
            let visual = Kitchen::read(&display).visual();
            let expected = match tick {
                119 => 1,
                240 | 639 => 3,
                640 => 4,
                _ => 2,
            };
            assert_eq!(visual[0], expected, "tick {tick}");
            assert_eq!(visual[1..], [0; 9]);
            let mut saved = Compound::default();
            kitchen.save(&mut saved, false);
            assert_eq!(Kitchen::read(&saved), kitchen, "tick {tick}");
        }
    }

    #[test]
    fn full_hearth_round_trips_every_slot_and_pine_yield() {
        let mut f = Fire {
            kitchen: full(),
            fuel: UNIT,
            heat: STEADY,
            ..Default::default()
        };
        let foods = [
            "civilization:cattail_rhizome",
            "civilization:wild_yam",
            "civilization:river_clam",
            "civilization:pine_cone",
            "civilization:wood_mushroom",
            "minecraft:beef",
            "minecraft:mutton",
            "minecraft:salmon",
            "minecraft:rabbit",
            "civilization:wood_grub",
        ];
        for (i, raw) in foods.into_iter().enumerate() {
            let mut m = meal(raw);
            if raw == "civilization:pine_cone" {
                m.yield_count = 2
            }
            assert!(point(i).iter().all(|v| (0.0..=1.0).contains(v)));
            assert_eq!(nearest(HITS[i], |_| true), Some(i));
            assert_eq!(f.kitchen.available(HITS[i], m.recipe), Some(i));
            f.kitchen.meals[i] = Some(m);
        }
        for r in RECIPES {
            assert!(f.kitchen.available(point(0), *r).is_none())
        }
        for _ in 0..311 {
            f.tick(false);
        }
        let mut restored = Fire::read(&f.save());
        assert_eq!(f, restored);
        for _ in 0..300 {
            f.tick(false);
            restored.tick(false);
        }
        assert_eq!(f, restored);
        assert!(f.kitchen.meals[3].unwrap().ready());
        let mut client = Compound::default();
        f.kitchen.save(&mut client, true);
        assert_eq!(Kitchen::read(&client).visual(), f.kitchen.visual());
    }
    #[test]
    fn client_clears_the_last_ash_meal_and_removed_tools() {
        let mut client = ModBlockEntity::default();
        let mut sync = |kitchen: &Kitchen| {
            let mut tag = Compound::default();
            kitchen.save(&mut tag, true);
            client.merge_update_tag(&tag);
            assert_eq!(Kitchen::read(&client.nbt), *kitchen);
        };

        let mut k = Kitchen::default();
        let mut clam = meal("civilization:river_clam");
        clam.progress = clam.recipe.done;
        k.meals[0] = Some(clam);
        sync(&k);
        k.meals[0] = None;
        sync(&k);

        k.spits = 1;
        k.plate = true;
        k.meals[4] = Some(meal("minecraft:salmon"));
        k.meals[8] = Some(clam);
        sync(&k);
        k.meals[8] = None;
        sync(&k);
        k.plate = false;
        sync(&k);
        k.meals[4] = None;
        sync(&k);
        k.spits = 0;
        sync(&k);
    }
    #[test]
    fn only_buried_food_can_finish_under_cover_or_residual_heat() {
        let lang = crate::lang::tests::Language::load("en_us");
        for stage in ["banked", "hot_ash"] {
            let mut k = full();
            k.meals[0] = Some(meal("civilization:wood_grub"));
            k.meals[4] = Some(meal("minecraft:porkchop"));
            k.meals[9] = Some(meal("civilization:river_clam"));
            for _ in 0..1500 {
                k.tick(stage);
            }
            assert!(k.meals[0].unwrap().ready());
            assert!(!k.meals[0].unwrap().burnt());
            for i in [4, 9] {
                assert_eq!(k.meals[i].unwrap().progress, 0)
            }
            let mut fire = Fire {
                kitchen: k,
                ..Fire::default()
            };
            if stage == "banked" {
                fire.fuel = UNIT;
                fire.heat = HOT;
                assert!(fire.toggle_bank());
            } else {
                fire.residual = RESIDUAL;
            }
            let refusal = fire
                .cook(|_| None, "minecraft:salmon", HITS[5], false, false)
                .unwrap();
            assert_eq!(refusal.consume, 0);
            assert_eq!(
                refusal.message.render(&lang),
                tr(&format!("action.civilization.cook.{stage}")).render(&lang)
            );
            let check = fire.cook(|_| None, "", HITS[4], false, false).unwrap();
            assert!(
                check
                    .message
                    .render(&lang)
                    .contains(&tr("action.civilization.cook.paused").render(&lang))
            );
        }
    }

    #[test]
    fn small_fire_halves_cooking_speed_and_roaring_fire_favors_spits() {
        // 50% speed over small fire, 175% on a spit and 125% elsewhere over flames.
        for (stage, slot, raw, ticks) in [
            ("small", 0, "civilization:river_clam", 480),
            ("small", 4, "civilization:wood_mushroom", 400),
            ("small", 8, "civilization:wood_mushroom", 400),
            ("roaring", 0, "civilization:river_clam", 192),
            ("roaring", 4, "civilization:wood_mushroom", 115),
            ("roaring", 8, "civilization:wood_mushroom", 160),
        ] {
            let mut k = full();
            k.meals[slot] = Some(meal(raw));
            for _ in 1..ticks {
                assert_eq!(k.tick(stage), 0, "{stage} at {slot}");
            }
            assert_eq!(k.tick(stage), 1 << slot, "{stage} at {slot}");
        }
    }

    #[test]
    fn cold_or_unlit_hearths_pause_every_station() {
        for stage in ["ash", "unlit"] {
            for i in 0..10 {
                assert_eq!(speed(stage, i), 0, "{stage} at {i}");
            }
        }
    }

    #[test]
    fn meat_needs_equipment_and_uses_the_nearest_available_station() {
        let mut k = Kitchen::default();
        let pork = meal("minecraft:porkchop").recipe;
        assert_eq!(k.available(point(4), pork), None);
        k.spits = 2;
        assert_eq!(k.available(point(4), pork), Some(5));
        k.plate = true;
        assert_eq!(k.available(point(9), pork), Some(9));
        assert_eq!(
            k.available(point(8), meal("civilization:wild_taro").recipe),
            Some(2)
        );
    }

    #[test]
    fn an_occupied_griddle_protects_both_halves_but_does_not_lock_an_empty_spit() {
        let w = crate::test_world::TestWorld::new(1);
        let mut fire = lit(1);
        fire.kitchen.spits = 1;
        fire.kitchen.plate = true;
        let raw = "minecraft:porkchop";
        fire.kitchen.meals[8] = Some(meal(raw));
        let take = |fire: &mut Fire, i: usize| {
            fire.cook(|id| Some(w.key(id)), "", HITS[i], true, false)
                .unwrap()
                .pickup
        };
        assert_eq!(take(&mut fire, 4), Some(ItemStack::of(w.key(SPIT))));
        assert_eq!(fire.kitchen.spits, 0);
        // Hitting the empty half retrieves the food before the shared griddle.
        assert_eq!(take(&mut fire, 9), Some(ItemStack::of(w.key(raw))));
        assert!(fire.kitchen.plate);
        assert_eq!(take(&mut fire, 9), Some(ItemStack::of(w.key(STONE))));
        assert!(fire.kitchen.empty());
    }

    #[test]
    fn when_the_ash_is_full_the_hint_only_suggests_compatible_equipment() {
        let lang = crate::lang::tests::Language::load("en_us");
        let mut fire = lit(1);
        for i in 0..4 {
            fire.kitchen.meals[i] = Some(meal("civilization:wild_yam"));
        }
        let saved = fire.save();
        for (raw, hint) in [
            ("minecraft:salmon", "need_spit"),
            ("civilization:river_clam", "need_ash"),
            ("civilization:wild_taro", "ash_full"),
        ] {
            let reply = fire.cook(|_| None, raw, point(1), false, false).unwrap();
            assert_eq!(reply.consume, 0);
            assert_eq!(
                reply.message.render(&lang),
                tr(&format!("action.civilization.cook.{hint}")).render(&lang),
            );
            assert_eq!(fire.save(), saved);
        }
    }

    #[test]
    fn the_rim_checks_nearby_food_but_the_center_collects_a_ready_meal_or_banks() {
        let lang = crate::lang::tests::Language::load("en_us");
        let w = crate::test_world::TestWorld::new(1);
        let mut fire = lit(1);
        for _ in 0..600 {
            fire.tick(false);
        }
        let key = |id: &str| Some(w.key(id));
        let center = [0.5, 0.2, 0.5];
        let near = HITS[2];
        for (raw, hit, seconds) in [
            ("civilization:wild_taro", near, 24),
            ("civilization:wood_grub", HITS[1], 5),
        ] {
            let placed = fire.cook(key, raw, hit, false, false).unwrap();
            assert_eq!(placed.consume, 1);
            let expected = Text::translate(
                "action.civilization.cook.start",
                vec![tr("journal.civilization.demo.ash"), number(seconds)],
            );
            assert_eq!(placed.message.render(&lang), expected.render(&lang));
        }
        // The grub needs 4.8 s at full flame. The taro is only one fifth done.
        for _ in 0..96 {
            fire.tick(false);
        }
        let progress = fire.cook(key, "", near, false, false).unwrap();
        assert!(progress.pickup.is_none());
        assert!(progress.message.render(&lang).contains("20%"));
        assert!(
            progress
                .message
                .render(&lang)
                .contains(&tr("action.civilization.cook.heating").render(&lang))
        );
        assert!(fire.cook(key, WOOD, center, false, false).is_none());
        assert!(fire.cook(key, "", center, true, false).is_none());
        let ready = fire.cook(key, "", center, false, false).unwrap();
        assert_eq!(
            ready.pickup,
            Some(ItemStack::of(w.key("civilization:roasted_grub")))
        );
        assert_eq!(ready.cooked_by, Some("ash"));
        assert!(
            fire.cook(key, "", center, false, false)
                .unwrap()
                .pickup
                .is_none()
        );
    }

    #[test]
    fn cold_ash_waits_until_the_last_meal_and_tool_have_been_returned() {
        use crate::test_world::{ALICE, CAMP, TestWorld};
        let mut w = TestWorld::new(1);
        w.join(ALICE);
        w.hearth(CAMP, 1);
        w.give(ALICE, 0, SPIT, 1);
        w.give(ALICE, 1, STONE, 1);
        w.give(ALICE, 2, "minecraft:porkchop", 2);
        assert!(w.cook(ALICE, CAMP, 4, 0, false));
        assert!(w.cook(ALICE, CAMP, 8, 1, false));
        assert!(!w.cook(ALICE, CAMP, 4, 2, false));
        w.ignite(ALICE, CAMP);
        w.advance(2099);
        assert!(w.cook(ALICE, CAMP, 4, 2, false));
        assert!(w.cook(ALICE, CAMP, 9, 2, false));
        w.advance(1);
        w.reload();
        w.advance(900);
        assert_eq!(w.stage(CAMP), "ash");
        // Clicking the empty half cannot detach a loaded griddle.
        for (i, (station, expected)) in [
            (8, "minecraft:porkchop"),
            (8, STONE),
            (4, "minecraft:porkchop"),
            (4, SPIT),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(w.take_ash(ALICE, CAMP), None);
            let slot = i as i32;
            assert!(w.cook(ALICE, CAMP, station, slot, false));
            assert_eq!(w.slot(ALICE, slot), Some(&ItemStack::of(w.key(expected))));
        }
        assert_eq!(w.take_ash(ALICE, CAMP), Some(1));
    }

    #[test]
    fn the_hearth_outline_includes_every_installed_tool() {
        let keys = crate::test_world::register(resolve_keys);
        let tools = [
            (1, SPIT, HITS[4]),
            (2, SPIT, HITS[5]),
            (4, SPIT, HITS[6]),
            (8, SPIT, HITS[7]),
            (16, STONE, HITS[8]),
        ];
        for rack in 0u8..32 {
            let mut fire = Fire::default();
            let installed = tools.into_iter().filter(|(bit, _, _)| rack & bit != 0);
            for (_, id, hit) in installed.clone() {
                let action = fire.cook(|_| None, id, hit, false, false).unwrap();
                assert_eq!(action.consume, 1);
            }
            let mut fire = Fire::read(&fire.save());
            assert_eq!(fire.kitchen.rack(), rack);
            if rack == 31 {
                for id in [SPIT, STONE] {
                    let extra = fire.cook(|_| None, id, HITS[4], false, false).unwrap();
                    assert_eq!(extra.consume, 0);
                }
            }
            let mut boxes = vec![];
            outline(&mut boxes, fire.kitchen.rack());
            assert_eq!(boxes.len(), rack.count_ones() as usize);
            let mut drops = vec![];
            fire.kitchen.drops(&keys, &mut drops);
            assert_eq!(
                drops.iter().map(ItemStack::count).sum::<u32>(),
                rack.count_ones()
            );
            for (_, id, hit) in installed {
                let action = fire
                    .cook(|id| keys.kitchen_item(id), "", hit, true, false)
                    .unwrap();
                let item = if id == SPIT { keys.spit } else { keys.griddle };
                assert_eq!(action.pickup, Some(ItemStack::of(item)));
            }
            assert!(fire.kitchen.empty());
        }
    }
    #[test]
    fn bad_or_legacy_data_cannot_invent_portions() {
        let mut nbt = Compound::default();
        assert!(Kitchen::read(&nbt).empty());
        nbt.insert(
            "meals".into(),
            Tag::List(
                [-1, 0, 1, 5, 8, 10]
                    .map(|i| {
                        Tag::compound([
                            ("slot", Tag::Int(i)),
                            ("progress", Tag::Int(i32::MAX)),
                            ("raw", Tag::String("minecraft:beef".into())),
                            ("yield", Tag::Int(100)),
                        ])
                    })
                    .to_vec(),
            ),
        );
        assert!(Kitchen::read(&nbt).empty());
        nbt.insert("griddle".into(), Tag::Int(1));
        let k = Kitchen::read(&nbt);
        assert_eq!(k.meals.iter().flatten().count(), 1);
        assert_eq!(k.meals[8].unwrap().yield_count, 1);
        assert!(k.meals[8].unwrap().burnt());
        // Even a corrupted timer must load at the same endpoint as a meal
        // that spent 18 seconds cooking and another 20 burning on coals.
        let mut normal = full();
        normal.meals[8] = Some(meal("minecraft:beef"));
        for _ in 0..38 * 20 {
            normal.tick("coals");
        }
        assert_eq!(k.meals[8], normal.meals[8]);
    }
}
