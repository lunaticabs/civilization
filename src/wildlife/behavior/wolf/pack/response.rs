//! Publish only the source and time of a real loss of health. The damage
//! hook borrows the victim, so deliver its observation at the end of the tick.
use super::*;

#[derive(Clone, Copy)]
struct Hit {
    victim: u32,
    causing: u32,
}

const HITS: AttachmentType<Vec<Hit>> = AttachmentType {
    namespace: "civilization",
    name: "wolf_hits",
    default: Vec::new,
    copy_on_death: false,
    sync: false,
    codec: None,
};

pub(crate) fn damage(h: &mut dyn LevelRandomHost, e: &LivingDamagePostEvent) {
    if animal(e.kind) != Some(Wolf) || e.container.health_damage() <= 0. {
        return;
    }
    let store = h.attachments();
    let mut hits = HITS
        .get_existing(store, Holder::Level)
        .ok()
        .flatten()
        .unwrap_or_default();
    let victim = e.entity as u32;
    if let Some(hit) = hits.iter_mut().find(|hit| hit.victim == victim) {
        hit.causing = e.source.causing as u32;
    } else {
        hits.push(Hit {
            victim,
            causing: e.source.causing as u32,
        });
    }
    let _ = HITS.set(store, Holder::Level, hits);
}

pub(crate) fn resolve_hits(h: &mut dyn ServerHost, l: LevelRef) {
    let Ok(Some(hits)) = HITS.remove(h.attachments(), Holder::Level) else {
        return;
    };
    let Some(now) = l.game_time(h) else { return };
    for hit in hits {
        if let Some(a) = h.entity(hit.victim)
            && a.level(h) == Some(l)
            && a.is_alive(h) == Some(true)
        {
            runtime::record_hit(h, a, hit.causing, now);
        }
    }
}
