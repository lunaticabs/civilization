//! GameTests are invoked once by Horizon on its server thread. The engine
//! owns the test instance and its result. A case must finish before returning.
use mod_api::*;
use std::sync::{Arc, OnceLock};

mod blocks;
mod hearth;
mod world;

type Check = Result<(), String>;
type Scenario = fn(&mut Arena<'_>) -> Check;
type Pos = [i32; 3];

// The registration hook also runs in ordinary worlds. Opt in at startup,
// before Horizon resolves a world's test definitions.
pub(crate) static ENABLED: OnceLock<bool> = OnceLock::new();
const TEMPLATE: &str = "civilization:gametest/arena";
const CASES: &[(&str, Scenario)] = &[
    ("civilization:wood", hearth::wood),
    ("civilization:kitchen", hearth::kitchen),
    ("civilization:cattail", blocks::cattail),
    ("civilization:tools", blocks::tools),
    ("civilization:collision", blocks::collision),
    ("civilization:carcass", world::carcass),
    ("civilization:basket", world::basket),
    ("civilization:wildlife", world::wildlife),
];

pub(crate) fn register(registry: &mut dyn GameTests) -> Result<(), &'static str> {
    for &(id, run) in CASES {
        registry.register(id, Arc::new(Case(id, run)))?;
        registry.register_test(id, GameTestDefinition::new(TEMPLATE.into(), id.into()))?;
    }
    Ok(())
}

struct Case(&'static str, Scenario);

impl GameTestFunction for Case {
    fn run(&self, host: &mut dyn ServerHost, context: &GameTestContext) -> GameTestResult {
        let mut t = Arena {
            host,
            level: context.level,
            context,
        };
        match t.run(self.1) {
            Ok(()) => GameTestResult::Pass,
            Err(error) => {
                GameTestResult::Fail(format!("{} at {:?}: {error}", self.0, context.origin))
            }
        }
    }
}

fn equal<T: std::fmt::Debug + PartialEq>(actual: T, expected: T, what: &str) -> Check {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{what}: expected {expected:?}, got {actual:?}"))
    }
}

struct Arena<'a> {
    host: &'a mut dyn ServerHost,
    level: LevelRef,
    context: &'a GameTestContext,
}

impl Arena<'_> {
    fn run(&mut self, scenario: Scenario) -> Check {
        // Horizon leaves the entities of a finished test in the level. Only
        // discard new items and creatures inside this attempt's template.
        let before = self.entities()?;
        let result = scenario(self);
        for e in self.entities()? {
            if !before.contains(&e)
                && (self.host.item_entity(e).is_some() || self.host.mob(e).is_some())
            {
                e.discard(self.host);
            }
        }
        result
    }

    fn pos(&self, relative: Pos) -> Pos {
        self.context.absolute_pos(relative)
    }

    fn set(&mut self, relative: Pos, id: &str) -> Check {
        let pos = self.pos(relative);
        let state = self
            .host
            .block_state_id(id)
            .ok_or_else(|| format!("unknown block {id}"))?;
        let flags = BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS;
        if self.level.block_state(self.host, pos) == Some(state) {
            return Ok(());
        }
        let changed = self
            .level
            .set_block(self.host, pos, state, flags)
            .map_err(|e| format!("set {id} at {relative:?}: {e:?}"))?;
        equal(changed, true, &format!("set {id} at {relative:?}"))
    }

    fn block(&self, relative: Pos) -> Result<String, String> {
        self.level
            .block_state(self.host, self.pos(relative))
            .map(|state| state.block().id(self.host))
            .ok_or_else(|| format!("unavailable block at {relative:?}"))
    }

    fn stack(&self, id: &str, count: u32) -> Result<ItemStack, String> {
        crate::paleo::stack(self.host, id, count)
            .ok_or_else(|| format!("cannot make {count} of {id}"))
    }

    fn entities(&self) -> Result<Vec<EntityRef>, String> {
        let a = self.pos([0, 0, 0]);
        let b = self.pos([6, 6, 6]);
        let min = std::array::from_fn(|i| f64::from(a[i].min(b[i])));
        let max = std::array::from_fn(|i| f64::from(a[i].max(b[i]) + 1));
        self.level
            .entities_in(self.host, min, max)
            .ok_or_else(|| "cannot enumerate test entities".into())
    }

    fn drops(&self) -> Result<Vec<ItemStack>, String> {
        self.entities()?
            .into_iter()
            .filter_map(|e| self.host.item_entity(e))
            .map(|item| {
                item.stack(self.host)
                    .ok_or_else(|| "unreadable dropped stack".into())
            })
            .collect()
    }

    fn use_on(
        &mut self,
        relative: Pos,
        held: Option<ItemStack>,
        sneak: bool,
    ) -> Result<ScopedActionResult, String> {
        self.use_at(relative, [0.5, 1., 0.5], held, sneak)
    }

    fn use_at(
        &mut self,
        relative: Pos,
        point: [f64; 3],
        held: Option<ItemStack>,
        sneak: bool,
    ) -> Result<ScopedActionResult, String> {
        let pos = self.pos(relative);
        let [mut x, y, mut z] = point;
        for _ in 0..self.context.rotation % 4 {
            (x, z) = (1. - z, x);
        }
        let point = [
            f64::from(pos[0]) + x,
            f64::from(pos[1]) + y,
            f64::from(pos[2]) + z,
        ];
        let hit = BlockHit::new(point, [0, 1, 0], false);
        self.act(
            pos,
            PlayerAction::UseOn {
                hand: Hand::Main,
                pos,
                hit,
            },
            held,
            sneak,
        )
    }

    fn break_block(
        &mut self,
        relative: Pos,
        held: Option<ItemStack>,
    ) -> Result<ScopedActionResult, String> {
        let pos = self.pos(relative);
        self.act(pos, PlayerAction::BreakBlock { pos }, held, false)
    }

    fn act(
        &mut self,
        pos: Pos,
        action: PlayerAction,
        held: Option<ItemStack>,
        sneak: bool,
    ) -> Result<ScopedActionResult, String> {
        // A scoped action uses a survival inventory and returns all its slots.
        // Never borrow the real client or leave the fake online between attempts.
        let player = self
            .host
            .fake_player(
                self.level,
                0xc17c_0000_0000_4000_8000_0000_0000_0001,
                "CivGameTest",
            )
            .ok_or("could not create GameTest player")?;
        let [x, y, z] = pos.map(f64::from);
        let setup = PlayerActionSetup::new(held, [x + 0.5, y + 2.62, z - 1.5], 0., 45., sneak);
        let result = player.perform_action_scoped(self.host, action, setup);
        if !player.remove_fake(self.host) {
            return Err("could not remove GameTest player".into());
        }
        result.map_err(|e| format!("{action:?} refused: {e:?}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry() {
        let mut registry = GameTestFunctions::default();
        register(&mut registry).unwrap();
        assert_eq!(registry.definitions().count(), CASES.len());
        for (id, def) in registry.definitions() {
            assert!(registry.resolve(&def.function).is_some());
            assert!(def.required);
            assert_eq!(def.structure, TEMPLATE);
            println!("GAME_TEST {id}");
        }
    }
}
