//! Short-lived facts shared by observers. Positions, survival and the
//! contents of a wolf's reports are always read at the time of observation.
use super::super::*;

#[derive(Clone, Copy)]
pub(super) struct Presence {
    pub uuid: u128,
    pub adult: bool,
    enabled: bool,
    level: LevelRef,
    checked: i64,
}

const PRESENCE: AttachmentType<Option<Presence>> = AttachmentType {
    namespace: "civilization",
    name: "wolf_presence",
    default: || None,
    copy_on_death: false,
    sync: false,
    codec: None,
};

fn cached(h: &mut dyn ServerHost, wolf: EntityRef) -> Option<Presence> {
    PRESENCE
        .get_existing(h.attachments(), Holder::Entity(wolf.id()))
        .ok()??
}

pub(super) fn invalidate(h: &mut dyn ServerHost, wolf: EntityRef) {
    let _ = PRESENCE.remove(h.attachments(), Holder::Entity(wolf.id()));
}

impl Presence {
    fn fresh(self, level: LevelRef, uuid: u128, now: i64) -> bool {
        self.level == level
            && self.uuid == uuid
            && (0..THINK_INTERVAL).contains(&now.saturating_sub(self.checked))
    }

    fn sample(h: &mut dyn ServerHost, level: LevelRef, m: MobRef, uuid: u128, now: i64) -> Self {
        let enabled = m.no_ai(h) != Some(true) && m.ai_paused(h) != Some(true);
        let status = Self {
            uuid,
            adult: enabled && m.living().baby(h) != Some(true),
            enabled,
            level,
            checked: now,
        };
        let _ = PRESENCE.set(
            h.attachments(),
            Holder::Entity(m.entity().id()),
            Some(status),
        );
        status
    }

    // The owner always checks its own AI before acting, even if a packmate
    // sampled it earlier. A disabled wolf publishes its absence too.
    pub fn own(h: &mut dyn ServerHost, level: LevelRef, m: MobRef, now: i64) -> Option<Self> {
        let uuid = cached(h, m.entity())
            .map(|p| p.uuid)
            .or_else(|| m.entity().uuid(h))?;
        let status = Self::sample(h, level, m, uuid, now);
        status.enabled.then_some(status)
    }

    pub fn resolve(
        h: &mut dyn ServerHost,
        level: LevelRef,
        uuid: u128,
        now: i64,
    ) -> Option<(EntityRef, Self)> {
        // Resolve in the current level even on a cache hit. A UUID may have
        // unloaded, died or returned with a different runtime handle.
        let wolf = level.entity_by_uuid(h, EntityUuid(uuid))?;
        if !wolf.is_alive(h)? {
            return None;
        }
        let status = match cached(h, wolf) {
            Some(p) if p.fresh(level, uuid, now) => p,
            _ => {
                // A roster may load before its members' first decisions.
                // The scheduler already verified species at level join.
                if schedule::species(h, wolf) != Some(Wolf) {
                    return None;
                }
                let mob = h.mob(wolf)?;
                Self::sample(h, level, mob, uuid, now)
            }
        };
        status.enabled.then_some((wolf, status))
    }
}

#[cfg(test)]
mod module_tests {
    use super::*;
    use mod_api::{prelude::ModStateHost, testing::FakeHost};

    fn status() -> Presence {
        Presence {
            uuid: 123,
            level: LevelRef::new(WorldEpoch::new(1), DimensionKey::OVERWORLD),
            adult: true,
            enabled: true,
            checked: 30,
        }
    }

    #[test]
    fn only_reuse_facts_for_this_wolf_within_one_decision_interval() {
        let p = status();
        assert!(p.fresh(p.level, p.uuid, 30));
        assert!(p.fresh(p.level, p.uuid, 34));
        assert!(!p.fresh(p.level, p.uuid, 35));
        assert!(!p.fresh(p.level, p.uuid, 29));
        assert!(!p.fresh(p.level, p.uuid + 1, 30));
        for other in [
            LevelRef::new(WorldEpoch::new(1), DimensionKey::NETHER),
            LevelRef::new(WorldEpoch::new(2), DimensionKey::OVERWORLD),
        ] {
            assert!(!p.fresh(other, p.uuid, 30));
        }
    }

    #[test]
    fn damage_alarm_and_death_invalidate_an_observers_fresh_sample() {
        use super::super::{Brain, runtime};
        let mut h = FakeHost::new();
        let wolf = EntityRef::new(WorldEpoch::new(1), 5);
        runtime::seed_memory(&mut h, wolf, Brain::default());
        for event in ["damage", "alarm", "death"] {
            PRESENCE
                .set(h.attachments(), Holder::Entity(wolf.id()), Some(status()))
                .unwrap();
            match event {
                "damage" => runtime::record_hit(&mut h, wolf, 17, 31),
                "alarm" => runtime::frighten(&mut h, wolf, 55),
                _ => runtime::died(&mut h, wolf),
            }
            assert!(cached(&mut h, wolf).is_none(), "{event}");
        }
    }

    #[test]
    fn presence_is_transient_and_can_be_invalidated_before_expiry() {
        let mut h = FakeHost::new();
        let wolf = EntityRef::new(WorldEpoch::new(1), 5);
        let holder = Holder::Entity(wolf.id());
        PRESENCE
            .set(h.attachments(), holder, Some(status()))
            .unwrap();
        assert!(cached(&mut h, wolf).unwrap().enabled);
        assert!(h.attachments.to_nbt().is_empty());
        invalidate(&mut h, wolf);
        assert!(cached(&mut h, wolf).is_none());
    }
}
