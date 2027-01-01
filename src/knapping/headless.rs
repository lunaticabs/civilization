use super::*;
use crate::test_world::{Pos, TestWorld};

/// Drive the server cursor with explicit input, without opening the timing UI.
pub(crate) struct Stone {
    pos: Pos,
    core: CoreState,
}

impl Stone {
    pub fn new(pos: Pos, raw: &str, target: &str) -> Self {
        let material = Material::from_item_id(raw).unwrap();
        let target = Target::from_str(target).unwrap();
        assert!(material.allowed_targets().contains(&target));
        Self {
            pos,
            core: CoreState {
                material,
                target,
                ..Default::default()
            },
        }
    }

    pub fn strike(&mut self, w: &TestWorld, accurate: bool) -> bool {
        // Choose a point on the server's own wave. The scoring and cooldown
        // paths are shared with the live strike handler.
        self.core.phase = if accurate { self.core.sweet_center } else { 0 };
        self.core
            .impact(self.pos, w.now, self.core.cursor(), false)
            .is_some()
    }

    pub fn collect(self, w: &mut TestWorld, player: u128, slot: i32) {
        let core = self.core;
        assert!(!core.shattered());
        assert_eq!(core.progress, hits_required(core.material, core.target));
        let id = output_item_id(core.material, core.target).unwrap();
        let (stack, _) = knapped_item(
            w.key(id),
            core.material,
            core.target,
            core.quality,
            core.flaws,
        );
        w.put(player, slot, stack);
        w.master(player, id, None);
    }
}

#[cfg(test)]
mod module_tests {
    use super::*;
    use crate::test_world::{ALICE, CAMP};

    #[test]
    fn a_paused_blade_keeps_progress_cooldown_and_quality_but_too_many_misses_shatter_it() {
        let mut world = TestWorld::new(1);
        world.join(ALICE);
        let mut stone = Stone::new(CAMP, "minecraft:flint", "blade");
        assert!(stone.strike(&world, true));
        stone.core.clear_session();
        stone.core = CoreState::from_nbt(&stone.core.to_nbt());
        world.advance(6);
        assert!(!stone.strike(&world, true));
        world.advance(1);
        assert!(stone.strike(&world, true));
        world.advance(7);
        assert!(stone.strike(&world, true));
        assert_eq!(stone.core.quality, 6);
        stone.collect(&mut world, ALICE, 0);
        assert_eq!(world.count(ALICE, "civilization:flint_blade"), 1);

        let mut brittle = Stone::new(CAMP, "civilization:obsidian_shard", "blade");
        assert!(brittle.strike(&world, false));
        assert!(!brittle.core.shattered());
        world.advance(7);
        assert!(brittle.strike(&world, false));
        assert!(brittle.core.shattered());
        assert_eq!(world.count(ALICE, "civilization:obsidian_blade"), 0);
    }
}
