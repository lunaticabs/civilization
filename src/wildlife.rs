//! Wild populations use the engine's mob pathfinding, damage and save format.
mod behavior;
pub(crate) use behavior::{damage, death, tick};
pub(crate) mod hunt;
mod model;
mod refuge;
use mod_api::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Species {
    Wolf,
    Hyena,
    Cat,
    Bear,
    Croc,
    Boar,
    Ox,
    Sheep,
    Deer,
}
use Species::*;

/// Future per-wolf taming progress in [0, 1]. Only the taming system will
/// own this value. Wild wolves have no progress or associated save data.
#[allow(dead_code, reason = "Reserved for the taming system")]
pub(crate) fn wolf_taming_level(_host: &mut dyn ServerHost, _wolf: EntityRef) -> f32 {
    0.
}

struct Population {
    species: Species,
    id: &'static str,
    max_health: f32,
    range: &'static str,
    group: [u32; 3], // weight, smallest and largest pack
}
const POPULATIONS: &[Population] = &[
    Population {
        species: Wolf,
        id: "civilization:dire_wolf",
        max_health: 20.,
        range: "forest birch_forest dark_forest plains sunflower_plains taiga snowy_taiga old_growth_spruce_taiga old_growth_pine_taiga windswept_forest grove snowy_plains",
        group: [7, 3, 5],
    },
    Population {
        species: Hyena,
        id: "civilization:hyena",
        max_health: 18.,
        range: "savanna savanna_plateau windswept_savanna badlands eroded_badlands wooded_badlands plains desert",
        group: [6, 2, 4],
    },
    Population {
        species: Cat,
        id: "civilization:smilodon",
        max_health: 44.,
        range: "jungle bamboo_jungle sparse_jungle forest dark_forest savanna windswept_hills windswept_forest stony_peaks",
        group: [3, 1, 1],
    },
    Population {
        species: Bear,
        id: "civilization:brown_bear",
        max_health: 64.,
        range: "taiga snowy_taiga old_growth_pine_taiga old_growth_spruce_taiga forest dark_forest windswept_hills grove windswept_forest jagged_peaks dripstone_caves",
        group: [4, 1, 1],
    },
    Population {
        species: Croc,
        id: "civilization:crocodile",
        max_health: 28.,
        range: "swamp mangrove_swamp river jungle sparse_jungle savanna",
        group: [9, 1, 2],
    },
    Population {
        species: Boar,
        id: "civilization:wild_boar",
        max_health: 22.,
        range: "forest plains birch_forest flower_forest sunflower_plains dark_forest old_growth_birch_forest swamp mangrove_swamp jungle bamboo_jungle sparse_jungle",
        group: [14, 2, 4],
    },
    Population {
        species: Ox,
        id: "civilization:aurochs",
        max_health: 38.,
        range: "plains sunflower_plains savanna savanna_plateau windswept_savanna meadow windswept_hills wooded_badlands",
        group: [12, 2, 4],
    },
    Population {
        species: Sheep,
        id: "civilization:wild_sheep",
        max_health: 14.,
        range: "meadow windswept_hills windswept_gravelly_hills windswept_forest stony_peaks snowy_slopes savanna_plateau badlands eroded_badlands desert",
        group: [13, 2, 5],
    },
    Population {
        species: Deer,
        id: "civilization:deer",
        max_health: 16.,
        range: "forest birch_forest old_growth_birch_forest dark_forest flower_forest meadow cherry_grove plains sunflower_plains taiga old_growth_pine_taiga old_growth_spruce_taiga snowy_taiga grove snowy_plains pale_garden",
        group: [14, 2, 4],
    },
];
pub(crate) fn animal(id: &str) -> Option<Species> {
    POPULATIONS.iter().find(|p| p.id == id).map(|p| p.species)
}

pub(crate) fn join(h: &mut dyn ServerHost, e: &EntityJoinLevelEvent) {
    let Some(pop) = POPULATIONS.iter().find(|p| p.id == e.kind) else {
        return;
    };
    let Some(entity) = e.entity_ref(h) else {
        return;
    };
    // Loaded animals need a fresh schedule even when their health was already migrated.
    behavior::track(h, entity, pop.species);
    restore_health_cap(h, LivingRef::new(entity), pop, e.loaded_from_disk);
}

struct HealthChange {
    bonus: f64,
    base: Option<f64>,
    refill: Option<f32>,
}

// Loading wolf NBT resets the untamed base to 8, clamping even a healthy bear.
fn health_change(
    max: f32,
    target: f32,
    loaded: bool,
    current: impl FnOnce() -> Option<f32>,
) -> Option<HealthChange> {
    const WOLF_BASE: f32 = 8.;
    if max != WOLF_BASE && (loaded || max != target) {
        return None;
    }
    // Only a loaded 8/8 save can be refilled. Preserve wounds and summons.
    Some(HealthChange {
        bonus: f64::from(target - WOLF_BASE),
        base: (max != WOLF_BASE).then_some(f64::from(WOLF_BASE)),
        refill: (loaded && current() == Some(WOLF_BASE)).then_some(target),
    })
}

fn restore_health_cap(h: &mut dyn ServerHost, living: LivingRef, pop: &Population, loaded: bool) {
    const HEALTH: &str = "minecraft:max_health";
    let Some(max) = living.max_health(h) else {
        return;
    };
    let Some(change) = health_change(max, pop.max_health, loaded, || living.health(h)) else {
        return;
    };
    // Install the permanent bonus first so lowering the base cannot clamp a fresh spawn.
    let bonus = AttributeModifier::new(
        Identifier::parse("civilization:wild_health").unwrap(),
        change.bonus,
        AttributeOperation::AddValue,
    );
    if !living.add_attribute_modifier(h, HEALTH, bonus, ModifierLifetime::Permanent) {
        return;
    }
    if let Some(base) = change.base {
        living.set_attribute_base(h, HEALTH, base);
    }
    if let Some(health) = change.refill {
        living.set_health(h, health);
    }
}

// Special spawners (patrols, village events, etc.) bypass biome lists.
const EXCLUDED: &str = "pig cow sheep mooshroom wolf camel_husk giant sulfur_cube happy_ghast sniffer strider villager wandering_trader trader_llama iron_golem zombie zombie_villager drowned husk skeleton stray bogged parched frostbite creeper spider cave_spider enderman witch slime phantom pillager vindicator evoker vex ravager illusioner endermite silverfish guardian elder_guardian warden creaking zombie_horse skeleton_horse zombie_nautilus blaze breeze ghast magma_cube hoglin piglin piglin_brute zoglin zombified_piglin wither_skeleton wither shulker ender_dragon allay snow_golem copper_golem";
fn natural(reason: SpawnReason) -> bool {
    !matches!(
        reason,
        SpawnReason::Command
            | SpawnReason::SpawnItemUse
            | SpawnReason::Dispenser
            | SpawnReason::Load
            | SpawnReason::DimensionTravel
            | SpawnReason::Bucket
            | SpawnReason::Breeding
    )
}
fn suppressed(kind: &str, reason: SpawnReason) -> bool {
    natural(reason)
        && kind
            .strip_prefix("minecraft:")
            .is_some_and(|id| EXCLUDED.split_whitespace().any(|name| name == id))
}
pub fn finalize(e: &mut FinalizeSpawnEvent) {
    if suppressed(e.kind, e.reason) {
        e.spawn_cancelled = true;
    }
}
fn shallows(y: i32, block: impl Fn(i32) -> Option<String>) -> bool {
    let water = |y| block(y).as_deref() == Some("minecraft:water");
    water(y)
        && (!water(y - 1) || !water(y - 2))
        && matches!(
            block(y + 1).as_deref(),
            Some("minecraft:water" | "minecraft:air")
        )
}
// A terrestrial template rejects water during its final obstruction check.
// Accept the crocodile only in clear, unfrozen shallows at both checks.
fn spawn_check(
    kind: &str,
    reason: SpawnReason,
    result: &mut SpawnCheck,
    shallow: impl FnOnce() -> bool,
) {
    if suppressed(kind, reason) {
        *result = SpawnCheck::Fail;
    } else if kind == "civilization:crocodile" && natural(reason) {
        *result = if shallow() {
            SpawnCheck::Succeed
        } else {
            SpawnCheck::Fail
        };
    }
}
pub fn position(h: &dyn Host, e: &mut MobSpawnPositionCheckEvent) {
    spawn_check(e.kind, e.reason, e.result, || {
        let [x, y, z] = e.pos.map(|x| x.floor() as i32);
        shallows(y, |y| {
            Some(e.level.block_state(h, [x, y, z])?.block().id(h))
        })
    });
}
pub fn placement(h: &dyn Host, e: &mut MobSpawnPlacementCheckEvent) {
    spawn_check(e.kind, e.reason, e.result, || {
        let BlockPos { x, y, z } = e.pos;
        shallows(y, |y| {
            Some(e.level.block_state(h, [x, y, z])?.block().id(h))
        })
    });
}
// The launcher runs this project natively. Horizon also checks a wasm
// build when packaging, where the SDK omits Registrar::entity_part.
fn attach<P: EntityPart>(r: &mut dyn Registrar, id: &str, part: P) {
    #[cfg(not(target_arch = "wasm32"))]
    r.entity_part(id, part);
    #[cfg(target_arch = "wasm32")]
    let _ = (r, id, part);
}

pub fn register(r: &mut dyn Registrar) {
    refuge::register(r);
    // Separate entries prevent a missing optional vanilla type from disabling all removals.
    for name in EXCLUDED.split_whitespace() {
        r.declare_biome_modifier_selecting(
            &format!("remove_{name}"),
            BiomeSelector::everywhere(),
            BiomeModifierOperation::RemoveSpawns {
                entity_types: vec![format!("minecraft:{name}")],
            },
        )
        .unwrap();
    }
    for p in POPULATIONS {
        let path = p.id.split_once(':').unwrap().1;
        let [weight, min_count, max_count] = p.group;
        let water = p.species == Croc;
        r.declare_spawn_placement(
            path,
            SpawnPlacementRule {
                placement: if water {
                    SpawnPlacementType::InWater
                } else {
                    SpawnPlacementType::OnGround
                },
                heightmap: if water {
                    Heightmap::OceanFloor
                } else {
                    Heightmap::MotionBlockingNoLeaves
                },
                light: if matches!(p.species, Sheep | Deer | Boar | Ox) {
                    SpawnLight::Bright
                } else {
                    SpawnLight::Any
                },
                spawnable_on: None,
                biome_tag: None,
            },
        )
        .unwrap();
        r.declare_biome_modifier(
            &format!("spawn_{path}"),
            BiomeModifier {
                biomes: p
                    .range
                    .split_whitespace()
                    .map(|b| format!("minecraft:{b}"))
                    .collect(),
                operation: BiomeModifierOperation::AddSpawns {
                    spawners: vec![BiomeModifierSpawner {
                        entity: p.id.into(),
                        weight,
                        min_count,
                        max_count,
                    }],
                },
            },
        )
        .unwrap();
        attach(r, p.id, behavior::Wild);
    }
    for id in [
        "minecraft:chicken",
        "minecraft:rabbit",
        "minecraft:cod",
        "minecraft:salmon",
        "minecraft:tropical_fish",
        "minecraft:parrot",
        "minecraft:fox",
        "minecraft:frog",
        "minecraft:turtle",
        "minecraft:goat",
        "minecraft:squid",
    ] {
        attach(r, id, behavior::Wary);
    }
    hunt::register(r);
}
pub fn renderers(e: &mut RegisterEntityRenderersEvent) {
    for p in POPULATIONS {
        e.renderers
            .register(p.id.into(), std::sync::Arc::new(model::Animal(p.species)));
    }
    hunt::renderers(e);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_full_legacy_save_is_healed_when_repairing_the_wolf_base() {
        for (species, target) in [(Wolf, 20.), (Bear, 64.)] {
            let pop = POPULATIONS.iter().find(|p| p.species == species).unwrap();
            let change = |max, loaded, hp| health_change(max, pop.max_health, loaded, || hp);
            let bonus = f64::from(target) - 8.;
            let old = change(8., true, Some(8.)).unwrap();
            assert_eq!(old.bonus, bonus);
            assert_eq!(old.base, None);
            assert_eq!(old.refill, Some(target));
            for (loaded, hp) in [(true, Some(3.)), (true, None), (false, Some(8.))] {
                let keep = change(8., loaded, hp).unwrap();
                assert_eq!(keep.bonus, bonus);
                assert_eq!(keep.refill, None);
            }
            let fresh = change(target, false, Some(8.)).unwrap();
            assert_eq!(fresh.base, Some(8.));
            assert_eq!(fresh.bonus, bonus);
            assert_eq!(fresh.refill, None);
            assert!(change(target, true, Some(8.)).is_none());
            assert!(change(30., false, Some(8.)).is_none());
        }
    }

    #[test]
    fn crocodiles_need_water_near_the_bed_and_room_above() {
        let water = "minecraft:water";
        let air = "minecraft:air";
        let bed = "minecraft:gravel";
        for (column, expected) in [
            ([bed, bed, water, air], SpawnCheck::Succeed),
            ([water, bed, water, air], SpawnCheck::Succeed),
            ([bed, water, water, water], SpawnCheck::Succeed),
            ([water, water, water, air], SpawnCheck::Fail),
            ([bed, bed, air, air], SpawnCheck::Fail),
            ([bed, water, water, "minecraft:ice"], SpawnCheck::Fail),
        ] {
            let mut result = SpawnCheck::Default;
            spawn_check(
                "civilization:crocodile",
                SpawnReason::Natural,
                &mut result,
                || shallows(64, |y| column.get((y - 62) as usize).map(|id| (*id).into())),
            );
            assert_eq!(result, expected, "{column:?}");
        }
    }

    #[test]
    fn both_spawn_hooks_suppress_excluded_mobs_and_leave_explicit_spawns_alone() {
        use SpawnCheck::*;
        use SpawnReason::{Command, Natural};
        let host = mod_api::testing::FakeHost::new();
        let level = host.level.level();
        let dimension = "minecraft:overworld";
        for (kind, reason, expected) in [
            ("minecraft:cow", Natural, Fail),
            ("minecraft:cow", Command, Default),
            ("civilization:deer", Natural, Default),
            ("civilization:crocodile", Command, Default),
            ("civilization:crocodile", Natural, Fail), // Unloaded column.
        ] {
            let mut placed = Default;
            let mut positioned = Default;
            crate::Mod.mob_spawn_placement_check(
                &host,
                &mut MobSpawnPlacementCheckEvent {
                    dimension,
                    kind,
                    reason,
                    pos: BlockPos::new(1, 64, -2),
                    default_result: true,
                    level,
                    spawner: None,
                    result: &mut placed,
                },
            );
            crate::Mod.mob_spawn_position_check(
                &host,
                &mut MobSpawnPositionCheckEvent {
                    dimension,
                    kind,
                    reason,
                    pos: [1.5, 64., -1.5],
                    level,
                    spawner: None,
                    mob: UnspawnedMobRef::new(WorldEpoch::new(1), 1),
                    result: &mut positioned,
                },
            );
            assert_eq!([placed, positioned], [expected; 2], "{kind} {reason:?}");
        }
    }

    #[test]
    fn creation_is_distinct_from_loading_or_summoning() {
        for id in [
            "minecraft:cow",
            "minecraft:creeper",
            "minecraft:villager",
            "minecraft:wolf",
            "minecraft:iron_golem",
            "minecraft:witch",
        ] {
            for reason in [
                SpawnReason::Natural,
                SpawnReason::ChunkGeneration,
                SpawnReason::Structure,
                SpawnReason::Event,
            ] {
                assert!(suppressed(id, reason))
            }
            for reason in [
                SpawnReason::Command,
                SpawnReason::Load,
                SpawnReason::Breeding,
                SpawnReason::SpawnItemUse,
            ] {
                assert!(!suppressed(id, reason))
            }
        }
        for id in [
            "minecraft:chicken",
            "minecraft:polar_bear",
            "minecraft:salmon",
            "minecraft:bee",
            "other:pig",
            "civilization:dire_wolf",
        ] {
            assert!(!suppressed(id, SpawnReason::Natural))
        }
    }
}
