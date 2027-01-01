use super::*;
use crate::test_world::{ALICE, BOB, feature::Terrain, register};
use mod_api::{prelude::PlayersHost, testing::FakeHost};

#[test]
fn the_scan_limits_allow_the_last_log_and_leaf_but_never_cut_a_partial_tree() {
    let line = |len| {
        move |[x, y, z]: Pos| match (x, y, z) {
            (0, -1, 0) => Ground,
            (0, y, 0) if y > 0 && y < len => Log,
            (0, y, 0) if y == len => Leaf(1),
            _ => Other,
        }
    };
    let plan = plan_cut([0; 3], &mut line(256)).unwrap();
    assert_eq!((plan.height, plan.logs.len()), (256, 255));
    assert_eq!(plan.leaves, [[0, 256, 0]]);
    assert!(plan_cut([0; 3], &mut line(257)).is_none());
    // Each log supports six leaves on a line. One extra leaf crosses the cap.
    let logs = (0..256).map(|i| [0, 0, i]).collect();
    let mut leaves = |[x, y, _]: Pos| {
        if y == 0 && (1..=6).contains(&x) {
            Leaf(x as u8)
        } else {
            Other
        }
    };
    assert_eq!(canopy(&logs, &mut leaves).unwrap().len(), 1536);
    assert!(
        canopy(&logs, &mut |p| if p == [0, 1, 0] {
            Leaf(1)
        } else {
            leaves(p)
        })
        .is_none()
    );
}

#[test]
fn no_crown_or_only_a_diagonal_leaf_cannot_authorize_felling() {
    let mut cells = HashMap::from([([0, 0, 0], Ground), ([0, 2, 0], Log), ([1, 3, 0], Leaf(1))]);
    let cut = [0, 1, 0];
    assert!(plan_cut(cut, &mut |p| cells.get(&p).copied().unwrap_or(Other)).is_none());
    cells.insert([0, 3, 0], Leaf(1));
    let plan = plan_cut(cut, &mut |p| cells.get(&p).copied().unwrap_or(Other)).unwrap();
    assert_eq!(plan.height, 2);
    assert_eq!(plan.leaves, [[0, 3, 0]]);
    cells.insert([1, 3, 1], Unknown);
    assert!(plan_cut(cut, &mut |p| cells.get(&p).copied().unwrap_or(Other)).is_none());
}

#[test]
fn only_the_cut_and_its_naturally_decaying_leaves_delay_drops_until_settled() {
    let (w, key) = register(|r| {
        (
            Terrain::new(
                r,
                &[
                    "minecraft:oak_log",
                    "minecraft:oak_leaves",
                    "minecraft:birch_leaves",
                ],
            ),
            r.item_key("minecraft:stick"),
        )
    });
    let mut host = FakeHost::new();
    host.join(BOB, 1);
    let entity = host.player(BOB).unwrap().entity();
    let level = host.level.level();
    let cut = [-317, 69, 719];
    let leaf = [-317, 72, 719];
    let oak = w.key("minecraft:oak_leaves");
    let natural = w.state_with(oak, &[("distance", "7"), ("persistent", "false")]);
    let other = w.state_with(
        w.key("minecraft:birch_leaves"),
        &[("distance", "7"), ("persistent", "false")],
    );
    let log = w.state(w.key("minecraft:oak_log"));
    let dimension = LevelDimension::Overworld;
    let nether =
        LevelDimension::of_level(LevelKey::try_from("minecraft:the_nether".to_owned()).unwrap());
    PENDING.lock().unwrap().push(Pending {
        cut,
        tree: fall::Tree::new(level, cut, [-316., 69., 719.], 3, 8),
        player: ALICE,
        level,
        dimension,
        ticks: SETTLE_TICKS,
        leaves: HashMap::from([(leaf, oak)]),
    });
    let stick = ItemStack::of(key);
    let held = |[x, y, z]: Pos, state, dimension, breaker, breaker_entity, tool| {
        let mut drops = vec![ItemDrop::new(stick.clone(), [0.; 3], [0.; 3], 10)];
        let mut event = BlockDropsEvent {
            dimension,
            pos: BlockPos::new(x, y, z),
            state,
            breaker,
            breaker_entity,
            tool,
            block_entity: None,
            drops: &mut drops,
            experience: 0,
            cancelled: false,
        };
        hold_drops(&w, &mut event);
        drops.is_empty()
    };
    assert!(!held(cut, log, dimension, None, None, None));
    assert!(!held(cut, log, dimension, Some(BOB), None, None));
    assert!(!held(leaf, log, dimension, Some(ALICE), None, None));
    assert!(!held(cut, log, nether, Some(ALICE), None, None));
    assert!(held(cut, log, dimension, Some(ALICE), None, None));
    assert!(settled().is_empty());
    assert!(!held(cut, log, dimension, Some(ALICE), None, None));
    assert!(!held(leaf, natural, nether, None, None, None));
    assert!(!held(leaf, natural, dimension, Some(BOB), None, None));
    assert!(!held(leaf, natural, dimension, None, Some(entity), None));
    assert!(!held(leaf, natural, dimension, None, None, Some(&stick)));
    assert!(!held(leaf, other, dimension, None, None, None));
    assert!(!held(cut, natural, dimension, None, None, None));
    assert!(held(leaf, natural, dimension, None, None, None));
    for _ in 2..8 {
        assert!(settled().is_empty());
    }
    let ready = settled();
    assert_eq!(ready.len(), 1);
    assert_eq!(ready[0].cut, cut);
    assert!(!held(leaf, natural, dimension, None, None, None));
    assert!(settled().is_empty());
}
