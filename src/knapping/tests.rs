use super::*;
use crate::lang::tests::Language;
use crate::test_world::{ALICE, BOB, CAMP, register};
use mod_api::{
    BlockPos, BlockStateRecord, LevelDimension,
    prelude::{BlockEntitiesHost, PlayersHost},
    testing::FakeHost,
};

#[test]
fn cursor_preserves_speed_across_turns_and_save_load() {
    for (material, step) in [
        (Material::Flint, 38),
        (Material::Obsidian, 45),
        (Material::Basalt, 33),
        (Material::Limestone, 33),
    ] {
        let mut core = CoreState {
            material,
            ..Default::default()
        };
        for tick in 1..=200 {
            core.advance();
            core = CoreState::from_nbt(&core.to_nbt());
            assert_eq!(
                core.phase_dir,
                if tick * step % 2000 < 1000 { 1 } else { -1 }
            );
            assert_eq!(
                core.cursor(),
                tick * step % 2000,
                "{material:?} at tick {tick}"
            );
        }
    }
}

#[test]
fn compensation_is_bounded_even_at_turns_and_wrap() {
    assert_eq!(judged_phase(15, 1980, 38), 20);
    assert_eq!(judged_phase(1030, 990, 38), 990);
    assert_eq!(judged_phase(1030, 530, 38), 970);
    assert_eq!(judged_phase(500, 539, 38), 500);
    assert_eq!(judged_phase(500, 386, 38), 386);
    assert_eq!(judged_phase(500, 385, 38), 500);
}

#[test]
fn pause_preserves_work() {
    let mut core = CoreState {
        progress: 1,
        quality: 2,
        flaws: 1,
        phase: 880,
        ..Default::default()
    };
    core.clear_session();
    let saved = CoreState::from_nbt(&core.to_nbt());
    assert_eq!(
        (saved.progress, saved.quality, saved.flaws, saved.cursor()),
        (1, 2, 1, 0)
    );
}

// Gameplay values in docs/paleolithic.md §2.2. Width is in percent of one sweep.
const SHAPES: &[(Material, Target, i32, i32)] = &[
    (Material::Flint, Target::Flake, 2, 30),
    (Material::Flint, Target::Blade, 3, 26),
    (Material::Flint, Target::Spearhead, 3, 24),
    (Material::Flint, Target::AxeHead, 4, 22),
    (Material::Obsidian, Target::Flake, 2, 24),
    (Material::Obsidian, Target::Blade, 3, 20),
    (Material::Obsidian, Target::Spearhead, 3, 18),
    (Material::Obsidian, Target::AxeHead, 4, 16),
    (Material::Basalt, Target::Flake, 4, 36),
    (Material::Basalt, Target::AxeHead, 5, 30),
    (Material::Limestone, Target::Flake, 2, 38),
];

#[test]
fn the_journal_lists_every_supported_shape_with_its_source_and_cost() {
    let mut recipes = vec![];
    journal(|raw, result, hits| recipes.push((raw, result, hits)));
    assert_eq!(recipes.len(), SHAPES.len());
    for (material, raw, name) in [
        (Material::Flint, "minecraft:flint", "flint"),
        (
            Material::Obsidian,
            "civilization:obsidian_shard",
            "obsidian",
        ),
        (Material::Basalt, "civilization:basalt_chunk", "basalt"),
        (
            Material::Limestone,
            "civilization:limestone_chunk",
            "limestone",
        ),
    ] {
        assert_eq!(material_name(raw), Some(name));
        assert_eq!(Material::from_str(name), Some(material));
        assert_eq!(Material::from_item_id(raw), Some(material));
        assert_eq!(Material::ALL[material.index()], material);
        assert!(material.particle_block_id().starts_with("minecraft:"));
        for &(m, target, cost, _) in SHAPES.iter().filter(|(m, ..)| *m == material) {
            let item = format!("civilization:{name}_{}", target.as_str());
            assert_eq!(Target::from_str(target.as_str()), Some(target));
            assert!(
                recipes.contains(&(raw, item.as_str(), cost as u32)),
                "{item}"
            );
            let core = CoreState {
                material: m,
                target,
                ..Default::default()
            };
            let loaded = CoreState::from_nbt(&core.to_nbt());
            assert_eq!((loaded.material, loaded.target), (m, target));
        }
    }
    for raw in [
        "civilization:sandstone_chunk",
        "civilization:quartzite_pebble",
        "other:flint",
    ] {
        assert_eq!(material_name(raw), None);
    }
}

#[test]
fn strike_edges_distinguish_perfect_normal_and_missed_hits_in_both_directions() {
    for &(material, target, _, width) in SHAPES {
        let perfect = 2 * width; // Middle 40% of the window.
        let edge = 5 * width;
        for (offset, gain, feedback) in [
            (perfect, 2, "perfect"),
            (perfect + 1, 1, "hit"),
            (edge, 1, "hit"),
            (edge + 1, 0, "miss"),
        ] {
            for sign in [-1, 1] {
                for phase_dir in [-1, 1] {
                    let mut core = CoreState {
                        material,
                        target,
                        phase: 500 + sign * offset,
                        phase_dir,
                        ..Default::default()
                    };
                    let impact = core.impact(CAMP, 50, core.cursor(), true).unwrap();
                    assert_eq!(
                        (impact.hit, core.quality, core.feedback.as_str()),
                        (gain > 0, gain, feedback),
                        "{core:?}"
                    );
                    assert_eq!(
                        (core.progress, core.flaws),
                        (i32::from(gain > 0), i32::from(gain == 0))
                    );
                    if gain == 0 {
                        assert_eq!(core.sweet_center, 500);
                    }
                }
            }
        }
    }
}

#[test]
fn a_miss_breaks_a_head_only_at_its_material_limit_and_never_breaks_a_flake() {
    for (material, limit) in [
        (Material::Flint, 3),
        (Material::Obsidian, 2),
        (Material::Basalt, 4),
        (Material::Limestone, 4),
    ] {
        for &target in material.allowed_targets() {
            let mut core = CoreState {
                material,
                target,
                ..Default::default()
            };
            for strike in 1..=limit {
                assert!(!core.shattered());
                core.impact(CAMP, strike * 7, 0, false).unwrap();
            }
            assert_eq!(
                core.shattered(),
                target != Target::Flake,
                "{material:?}, {target:?}"
            );
        }
    }
}

#[test]
fn flake_quality_changes_max_damage_and_is_preserved_in_saved_components() {
    let world = crate::test_world::TestWorld::new(1);
    let host = &world.host;
    let lang = Language::load("en_us");
    for (material, durability) in [
        (Material::Flint, [12, 16, 20]),
        (Material::Obsidian, [8, 10, 13]),
        (Material::Basalt, [18, 24, 30]),
        (Material::Limestone, [6, 8, 10]),
    ] {
        let id = output_item_id(material, Target::Flake).unwrap();
        let key = world.key(id);
        let hits = hits_required(material, Target::Flake);
        for (score, flaws, percent, expected) in [
            (hits - 1, 0, 75, durability[0]),
            (hits, 0, 100, durability[1]),
            (hits * 2, 1, 100, durability[1]),
            (hits * 2, 0, 125, durability[2]),
        ] {
            let (item, quality) = knapped_item(key, material, Target::Flake, score, flaws);
            let label = match percent {
                75 => "Crude",
                100 => "Standard",
                125 => "Keen",
                _ => unreachable!(),
            };
            let title = quality.title(material, Target::Flake).render(&lang);
            assert!(title.contains(label) && title.contains("Flake"), "{title}");
            let restored =
                ItemStack::from_saved_nbt(host, &item.to_saved_nbt(host).unwrap()).unwrap();
            assert_eq!(
                crate::paleo::haft::limit(&restored, 0),
                expected,
                "{material:?} score {score} flaws {flaws}"
            );
            assert_eq!(
                crate::paleo::int(&restored, "civilization:quality"),
                Some(percent)
            );
        }
    }
}

#[test]
fn the_fifth_blow_can_decide_a_basalt_axe_quality_without_overriding_tool_durability() {
    let (_, [key]) = crate::test_items(["civilization:basalt_axe_head"]);
    for (score, flaws, percent) in [(7, 0, 100), (8, 0, 125), (10, 1, 100)] {
        let (head, _) = knapped_item(key, Material::Basalt, Target::AxeHead, score, flaws);
        assert_eq!(
            crate::paleo::int(&head, "civilization:quality"),
            Some(percent)
        );
        assert_eq!(crate::paleo::haft::limit(&head, 0), 0);
    }
}

#[test]
fn reloading_a_worked_core_releases_its_owner_but_keeps_progress_and_quality() {
    let mut host = FakeHost::new();
    let worked = CoreState {
        material: Material::Basalt,
        target: Target::AxeHead,
        progress: 3,
        flaws: 1,
        quality: 5,
        active_player: Some(BOB),
        sweet_center: 724,
        phase: 333,
        phase_dir: -1,
        idle_ticks: 13,
        last_strike_tick: 47,
        feedback: "hit".into(),
        feedback_ticks: 1,
    };
    host.level.block_entity(CAMP).data = worked.to_nbt();
    let level = host.level.level();
    let entity = host.block_entity(level, CAMP).unwrap();
    let before = CoreState::from_nbt(&entity.data(&host).unwrap());
    assert_eq!(before.active_player, Some(BOB));
    assert_eq!(before.feedback, "hit");
    assert_eq!((before.feedback_ticks, before.idle_ticks), (1, 13));
    let id = register(|r| {
        r.block_entity_type(KNAPPING_CORE_ID)
            .blocks(&[KNAPPING_CORE_ID])
            .build()
    });
    KnappingCoreEntityPart.block_entity_on_load(
        HostSide::Server(&mut host),
        &mut BlockEntityOnLoadEvent {
            id,
            entity,
            level,
            pos: CAMP,
        },
    );
    let after = CoreState::from_nbt(&entity.data(&host).unwrap());
    assert_eq!(
        (after.material, after.target),
        (Material::Basalt, Target::AxeHead)
    );
    assert_eq!(
        (
            after.progress,
            after.flaws,
            after.quality,
            after.sweet_center
        ),
        (3, 1, 5, 724)
    );
    assert_eq!(after.active_player, None);
    assert_eq!(
        (after.cursor(), after.feedback_ticks, after.idle_ticks),
        (0, 0, 0)
    );
    assert!(after.feedback.is_empty());
}

#[test]
fn unsupported_saved_shapes_fall_back_to_practice_and_invalid_work_is_clamped() {
    let data = Compound::from([
        ("material".into(), Tag::String("limestone".into())),
        ("target".into(), Tag::String("blade".into())),
        ("progress".into(), Tag::Int(-1)),
        ("flaws".into(), Tag::Int(-2)),
        ("quality".into(), Tag::Int(-3)),
        ("active_player".into(), Tag::String("unknown".into())),
        ("phase".into(), Tag::Int(5000)),
        ("phase_dir".into(), Tag::Int(0)),
        ("sweet_center".into(), Tag::Int(-100)),
    ]);
    let core = CoreState::from_nbt(&data);
    assert_eq!(
        (core.material, core.target),
        (Material::Limestone, Target::Flake)
    );
    assert_eq!((core.progress, core.flaws, core.quality), (0, 0, 0));
    assert_eq!(core.active_player, None);
    assert_eq!(
        (core.phase, core.phase_dir, core.sweet_center),
        (1000, 1, 200)
    );
}

#[test]
fn empty_hand_cycles_a_fresh_core_but_cannot_change_active_or_started_work() {
    let mut h = FakeHost::new();
    h.join(ALICE, 1);
    let player = h.player(ALICE).unwrap();
    let level = h.level.level();
    let lang = Language::load("en_us");
    let message = |h: &FakeHost| {
        h.players
            .get(ALICE)
            .unwrap()
            .action_bar
            .last()
            .unwrap()
            .render(&lang)
    };
    assert_eq!(
        handle_empty_or_collect(&mut h, player, level, CAMP),
        InteractionResult::Pass
    );
    let mut core = CoreState {
        material: Material::Basalt,
        ..Default::default()
    };
    h.level.block_entity(CAMP).data = core.to_nbt();
    for target in [Target::AxeHead, Target::Flake] {
        assert_eq!(
            handle_empty_or_collect(&mut h, player, level, CAMP),
            InteractionResult::Success
        );
        let saved = CoreState::from_nbt(&h.level.block_entity_at(CAMP).unwrap().data);
        assert_eq!(saved.target, target);
        assert!(!message(&h).contains("only"));
        assert_eq!(h.sounds.last().unwrap().at, [0.5, 69.2, -1.5]);
    }
    for (progress, owner) in [(0, Some(BOB)), (1, None)] {
        core.progress = progress;
        core.active_player = owner;
        let before = core.to_nbt();
        h.level.block_entity(CAMP).data = before.clone();
        assert_eq!(
            handle_empty_or_collect(&mut h, player, level, CAMP),
            InteractionResult::Consume
        );
        assert_eq!(h.level.block_entity_at(CAMP).unwrap().data, before);
        if owner.is_none() {
            assert!(message(&h).contains("resume"));
        }
    }
    core.material = Material::Limestone;
    core.progress = 0;
    h.level.block_entity(CAMP).data = core.to_nbt();
    assert_eq!(
        handle_empty_or_collect(&mut h, player, level, CAMP),
        InteractionResult::Success
    );
    let hint = message(&h);
    assert!(
        hint.contains("Limestone Flake only") && hint.contains("2 hits"),
        "{hint}"
    );
}

#[test]
fn cores_need_a_sturdy_floor_and_do_not_get_replaced_by_another_block() {
    let mut blocks = vec![];
    declare_blocks(&mut BlocksEvent {
        blocks: &mut blocks,
    });
    let block = blocks
        .iter()
        .find(|block| block.id == KNAPPING_CORE_ID)
        .unwrap();
    assert_eq!(block.properties.replaceable, Some(false));
    assert_eq!(block.properties.requires_tool, Some(false));
    assert_eq!(block.properties.occludes, Some(false));
    assert_eq!(block.properties.push_reaction, Some(PushReaction::Popped));
    assert!(block.properties.hardness.is_some_and(|h| h > 0. && h < 1.));
    assert!(
        block
            .properties
            .explosion_resistance
            .is_some_and(|v| v > 0.)
    );
    assert_eq!(block.properties.sounds.as_deref(), Some("minecraft:stone"));

    struct Floor(Option<bool>);
    impl LevelHost for Floor {
        fn face_sturdy(
            &self,
            pos: [i32; 3],
            face: BlockFace,
            support: SupportType,
        ) -> Option<bool> {
            assert_eq!(pos, [2, 68, -3]);
            assert_eq!((face, support), (BlockFace::Up, SupportType::Full));
            self.0
        }
    }
    let key = register(|r| r.block_key(KNAPPING_CORE_ID));
    let mut event = CanSurviveEvent {
        dimension: LevelDimension::Overworld,
        pos: BlockPos::new(2, 69, -3),
        state: BlockStateRecord::new(key, 0).into(),
    };
    for support in [Some(true), Some(false), None] {
        assert_eq!(
            KnappingCoreBlockPart.can_survive(&Floor(support), &mut event),
            support
        );
    }
}

#[test]
fn session_reach_is_measured_from_the_stone_and_includes_exactly_six_blocks() {
    let pos = [-7, 81, 3];
    let center = [-6.5, 81.25, 3.5];
    assert!(!in_reach(None, pos));
    assert!(in_reach(Some(center), pos));
    for axis in 0..3 {
        for sign in [-1., 1.] {
            let mut p = center;
            p[axis] += sign * 6.;
            assert!(in_reach(Some(p), pos));
            p[axis] += sign * 0.001;
            assert!(!in_reach(Some(p), pos));
        }
    }
    assert!(!in_reach(Some([-2.5, 85.25, 7.5]), pos));
}

#[test]
fn session_ticks_decay_feedback_and_stop_on_distance_tool_loss_or_eight_seconds_idle() {
    for (too_far, has_hammer) in [(true, true), (false, false)] {
        let mut core = CoreState::default();
        assert!(!core.tick_session(too_far, has_hammer));
        assert_eq!(core.cursor(), 0);
    }
    let mut core = CoreState {
        idle_ticks: 156,
        phase: 500,
        ..Default::default()
    };
    core.impact(CAMP, 0, 500, true).unwrap();
    assert_eq!(core.feedback_ticks, 14);
    for tick in 1..160 {
        assert!(core.tick_session(false, true));
        assert_eq!(core.cursor(), (500 + 38 * tick) % 2000);
        assert_eq!(core.feedback_ticks, (14 - tick).max(0));
    }
    assert!(!core.tick_session(false, true));
    assert_eq!(core.progress, 1);
}

#[test]
fn the_finished_stage_follows_the_last_required_hit_for_every_shape() {
    for &(material, target, hits, _) in SHAPES {
        let mut core = CoreState {
            material,
            target,
            ..Default::default()
        };
        let mut last = core.visual_stage();
        assert_eq!(last, 0);
        for i in 1..=hits {
            let previous = core.sweet_center;
            core.phase = previous;
            assert!(
                core.impact(CAMP, 7 * i64::from(i), previous, true)
                    .unwrap()
                    .hit
            );
            let stage = core.visual_stage();
            assert!(stage >= last);
            last = stage;
            if i == hits {
                assert_eq!(stage, 4);
                assert_eq!(core.sweet_center, previous);
            } else {
                assert!((1..=3).contains(&stage));
                assert!((220..=780).contains(&core.sweet_center));
            }
        }
        assert_eq!(visual_stage(hits + 1, hits), 4);
    }
}

#[test]
fn survival_hammers_can_chip_on_hits_or_misses_but_creative_hammers_never_do() {
    for phase in [0, 500] {
        let mut losses = 0;
        for tick in 0..16384 {
            for creative in [false, true] {
                let mut core = CoreState {
                    phase,
                    ..Default::default()
                };
                let hit = core.impact([-7, 69, 11], tick, phase, creative).unwrap();
                if creative {
                    assert!(!hit.chipped);
                } else {
                    losses += i32::from(hit.chipped);
                }
            }
        }
        // Fixed inputs make this a deterministic check of the 12% rule.
        let rate = losses as f64 / 16384.;
        assert!((0.114..0.126).contains(&rate), "{phase}: {rate}");
    }
}

#[test]
fn replay_a_basalt_axe_with_a_miss_and_two_chipped_hammers_across_saved_ticks() {
    // Replay the player's inputs, independent of the current sweet spot. The
    // block entity is restored on every server tick, just as in live play.
    let mut core = CoreState {
        material: Material::Basalt,
        target: Target::AxeHead,
        last_strike_tick: 0,
        ..Default::default()
    };
    let mut chipped_at = vec![];
    for tick in 1..=169 {
        core = CoreState::from_nbt(&core.to_nbt());
        assert!(core.tick_session(false, true));
        if [9, 45, 83, 112, 141, 169].contains(&tick) {
            let impact = core.impact([3, 80, 7], tick, core.cursor(), false).unwrap();
            assert_eq!(impact.hit, tick != 9, "tick {tick}");
            if impact.chipped {
                chipped_at.push(tick);
            }
        }
    }
    assert_eq!(chipped_at, [9, 45]);
    assert_eq!((core.progress, core.quality, core.flaws), (5, 10, 1));
    assert_eq!(core.visual_stage(), 4);
}

#[test]
fn detached_or_unrelated_block_entities_do_not_advance_the_knapping_session() {
    use mod_api::{ModBlockEntity, ModBlockEntityView};
    let mut host = FakeHost::new();
    for (id, owner, expected) in [
        ("other:core", Some(ALICE), BlockEntityTickReply::Unchanged),
        (KNAPPING_CORE_ID, None, BlockEntityTickReply::Unchanged),
        (KNAPPING_CORE_ID, Some(ALICE), BlockEntityTickReply::Changed),
    ] {
        let mut ticking = BlockEntityTicksEvent {
            block: id,
            ticks: false,
        };
        KnappingCoreEntityPart.block_entity_ticks(&host, &mut ticking);
        assert_eq!(ticking.ticks, id == KNAPPING_CORE_ID);
        let mut entity = ModBlockEntity::new(id.to_owned(), Default::default());
        let core = CoreState {
            progress: 1,
            quality: 2,
            active_player: owner,
            phase: 230,
            ..Default::default()
        };
        entity.nbt = core.to_nbt();
        let mut reply = BlockEntityTickReply::Changed;
        KnappingCoreEntityPart.block_entity_tick(
            &mut host,
            &mut BlockEntityTickEvent {
                reply: &mut reply,
                pos: CAMP,
                entity: ModBlockEntityView::new(&mut entity),
            },
        );
        assert_eq!(reply, expected);
        if expected == BlockEntityTickReply::Unchanged {
            assert_eq!(entity.nbt, core.to_nbt());
        } else {
            let detached = CoreState::from_nbt(&entity.nbt);
            assert_eq!(detached.active_player, None);
            assert_eq!(
                (detached.progress, detached.quality, detached.cursor()),
                (1, 2, 0)
            );
        }
    }
}
