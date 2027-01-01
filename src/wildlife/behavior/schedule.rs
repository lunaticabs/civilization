//! One server pass per level. The engine's attachment index follows entity
//! residency, including cancelled joins, chunk unloads and dimension changes.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicI32, Ordering},
};

struct Animal {
    species: Species,
    last_age: AtomicI32,
}

impl Animal {
    fn new(species: Species, age: i32) -> Self {
        Self {
            species,
            last_age: AtomicI32::new(age),
        }
    }

    // Loaded does not mean ticking. Follow the template's actual tick,
    // including single steps while frozen, and never replay missed ticks.
    // Only the age changes, so the shared index needs no per-tick rewrites.
    fn advanced(&self, age: i32) -> bool {
        self.last_age.swap(age, Ordering::Relaxed) != age
    }
}

const ANIMALS: AttachmentType<Option<Arc<Animal>>> = AttachmentType {
    namespace: "civilization",
    name: "wildlife_schedule",
    default: || None,
    copy_on_death: false,
    sync: false,
    codec: None,
};

pub(in crate::wildlife) fn track(h: &mut dyn ServerHost, entity: EntityRef, species: Species) {
    let animal = Animal::new(species, entity.tick_count(h).unwrap_or_default());
    if let Err(err) = ANIMALS.set(
        h.attachments(),
        Holder::Entity(entity.id()),
        Some(Arc::new(animal)),
    ) {
        static WARN: std::sync::Once = std::sync::Once::new();
        WARN.call_once(|| {
            eprintln!(
                "[civilization] failed to schedule {species:?} {}: {err:?}",
                entity.id()
            );
        });
    }
}

pub(super) fn untrack(h: &mut dyn ServerHost, entity: EntityRef) {
    // The dying mob can remain in the level for its death animation.
    let _ = ANIMALS.remove(h.attachments(), Holder::Entity(entity.id()));
}

pub(super) fn species(h: &mut dyn ServerHost, entity: EntityRef) -> Option<Species> {
    ANIMALS
        .with_decoded(h.attachments(), Holder::Entity(entity.id()), |entry| {
            Some(entry?.as_deref()?.species)
        })
        .ok()
        .flatten()
}

pub(crate) fn tick(h: &mut dyn ServerHost, level: LevelRef) {
    if let Some(now) = level.game_time(h)
        && let Ok(animals) = h.query(&ANIMALS)
    {
        // A snapshot does not borrow the host. A previous animal's actions
        // may have removed a later one since the snapshot was captured.
        for row in animals.iter().flatten() {
            let (AttachmentHolder::Entity(entity), Some(animal)) = (row.holder, row.value) else {
                continue;
            };
            if entity.level(h) == Some(level)
                && entity.tick_count(h).is_some_and(|age| animal.advanced(age))
            {
                let _ = think(h, level, now, entity, animal.species);
            }
        }
    }
    // Publish damage after every animal has had its turn, as in the mob pass.
    wolf::resolve_hits(h, level);
}

#[cfg(test)]
mod module_tests {
    use super::*;
    use mod_api::{prelude::ModStateHost, testing::FakeHost};

    #[test]
    fn only_a_new_entity_tick_allows_an_update() {
        let wolf = Animal::new(Wolf, 37);
        assert!(!wolf.advanced(37)); // Joined after the mob pass.
        assert!(wolf.advanced(38));
        assert!(!wolf.advanced(38)); // Still resident, but no longer ticking.
        assert!(wolf.advanced(54));
        assert!(!wolf.advanced(54)); // Never catch up by replaying missed ticks.

        let deer = Animal::new(Deer, i32::MAX);
        assert!(deer.advanced(i32::MIN));
        assert!(!deer.advanced(i32::MIN));
    }

    #[test]
    fn snapshots_share_the_cursor_but_death_and_saving_do_not_keep_it() {
        let mut host = FakeHost::new();
        let entity = EntityRef::new(WorldEpoch::new(1), 42);
        let holder = Holder::Entity(entity.id());
        let wolf = Arc::new(Animal::new(Wolf, 0));
        ANIMALS
            .set(host.attachments(), holder, Some(wolf.clone()))
            .unwrap();
        let snapshot = ANIMALS.get(host.attachments(), holder).unwrap().unwrap();
        assert_eq!(species(&mut host, entity), Some(Wolf));
        assert!(wolf.advanced(1));
        assert!(!snapshot.advanced(1));
        assert!(host.attachments.to_nbt().is_empty());
        untrack(&mut host, entity);
        assert_eq!(species(&mut host, entity), None);
        assert!(!ANIMALS.has(host.attachments(), holder).unwrap());
    }
}
