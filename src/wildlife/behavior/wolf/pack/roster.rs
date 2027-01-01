//! Only the succession order is saved. Handles, paths and fears are transient.
use super::*;
use std::sync::Arc;

type Roster = Arc<[u128]>;
const MEMBERS: AttachmentType<Roster> = AttachmentType {
    namespace: "civilization",
    name: "wolf_pack",
    default: Roster::default,
    copy_on_death: false,
    sync: false,
    codec: Some(AttachmentCodec {
        encode: |ids| {
            let mut data = Compound::default();
            let words = ids.iter().flat_map(|&id| [(id >> 64) as i64, id as i64]);
            data.insert("members".into(), Tag::LongArray(words.collect()));
            Ok(data)
        },
        decode: |data| {
            let Some(Tag::LongArray(words)) = data.get(&"members".into()) else {
                return Err(AttachmentError::Decode);
            };
            let (pairs, rest) = words.as_chunks::<2>();
            if !(2..=LIMIT).contains(&pairs.len()) || !rest.is_empty() {
                return Err(AttachmentError::Decode);
            }
            let mut ids = Vec::with_capacity(pairs.len());
            for &[hi, lo] in pairs {
                let id = (hi as u128) << 64 | lo as u64 as u128;
                if ids.contains(&id) {
                    return Err(AttachmentError::Decode);
                }
                ids.push(id);
            }
            Ok(ids.into())
        },
    }),
};

fn read(h: &mut dyn ServerHost, wolf: EntityRef) -> Option<Roster> {
    MEMBERS
        .get_existing(h.attachments(), Holder::Entity(wolf.id()))
        .ok()?
}

// Recruitment changes a saved roster. Confirm eligibility immediately,
// even if a recent decision still shows the candidate as available.
fn active(h: &mut dyn ServerHost, wolf: EntityRef) -> bool {
    schedule::species(h, wolf) == Some(Wolf)
        && wolf.is_alive(h) == Some(true)
        && h.mob(wolf)
            .is_some_and(|m| m.no_ai(h) != Some(true) && m.ai_paused(h) != Some(true))
}

// Only an unattached animal recruits. Crossing an existing pack cannot
// replace a leader or merge the two groups. Never edit a partial roster.
fn recruit(h: &mut dyn ServerHost, l: LevelRef, a: EntityRef, pos: Point) -> Option<Roster> {
    let mut nearby = l.entities_in(h, pos.map(|v| v - 12.), pos.map(|v| v + 12.))?;
    nearby.retain(|&b| {
        b != a && active(h, b) && b.position(h).is_some_and(|p| distance(p, pos) <= 12.)
    });
    nearby.sort_unstable_by_key(|b| b.id());
    let mut group = vec![a];
    for b in nearby {
        if let Some(ids) = read(h, b) {
            if ids.len() >= LIMIT {
                continue;
            }
            let members = ids
                .iter()
                .map(|&id| resolve(h, l, id))
                .collect::<Option<Vec<_>>>();
            if let Some(mut members) = members {
                members.push(a);
                return save(h, &members);
            }
        } else if group.len() < LIMIT {
            group.push(b);
        }
    }
    if group.len() < 2 {
        return None;
    }
    // Spawn order breaks ties just once. Later loads use the saved UUIDs.
    group.sort_unstable_by_key(|b| (LivingRef::new(*b).baby(h) == Some(true), b.id()));
    if LivingRef::new(group[0]).baby(h) == Some(true) {
        return None;
    }
    save(h, &group)
}

fn save(h: &mut dyn ServerHost, group: &[EntityRef]) -> Option<Roster> {
    let ids: Roster = group.iter().map(|b| b.uuid(h)).collect::<Option<_>>()?;
    for b in group {
        MEMBERS
            .set(h.attachments(), Holder::Entity(b.id()), ids.clone())
            .ok()?;
    }
    Some(ids)
}

pub(super) fn members(
    h: &mut dyn ServerHost,
    l: LevelRef,
    a: EntityRef,
    pos: Point,
    now: i64,
    next_scan: &mut i64,
) -> Option<Roster> {
    if let Some(ids) = read(h, a) {
        return Some(ids);
    }
    if now < *next_scan {
        return None;
    }
    *next_scan = now + 40;
    recruit(h, l, a, pos)
}

fn resolve(h: &mut dyn ServerHost, l: LevelRef, id: u128) -> Option<EntityRef> {
    l.entity_by_uuid(h, EntityUuid(id))
        .filter(|&b| active(h, b))
}

// A missing chunk is not a death. Only a confirmed death frees a place.
pub(in crate::wildlife::behavior::wolf) fn died(
    h: &mut dyn ServerHost,
    a: EntityRef,
) -> Option<()> {
    let ids = read(h, a)?;
    let l = a.level(h)?;
    let dead = a.known_uuid(h)?;
    let remaining: Roster = ids.iter().copied().filter(|&id| id != dead).collect();
    for &id in remaining.iter() {
        if let Some(b) = l.entity_by_uuid(h, EntityUuid(id))
            && read(h, b).as_ref() == Some(&ids)
        {
            let holder = Holder::Entity(b.id());
            if remaining.len() < 2 {
                let _ = MEMBERS.remove(h.attachments(), holder);
            } else {
                let _ = MEMBERS.set(h.attachments(), holder, remaining.clone());
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_preserves_full_uuids_and_succession_order() {
        let codec = MEMBERS.codec.unwrap();
        let ids: Roster = [u128::MAX, 17, 1 << 127, 0, (1 << 64) + 77].into();
        let tag = (codec.encode)(&ids).unwrap();
        assert_eq!((codec.decode)(&tag).unwrap(), ids);
    }

    #[test]
    fn reject_duplicates_incomplete_ids_and_oversized_packs() {
        let codec = MEMBERS.codec.unwrap();
        for words in [
            vec![1, 2],
            vec![1, 2, 3, 4, 5],
            vec![1, 2, 1, 2],
            (0..12).collect(),
        ] {
            let mut tag = Compound::default();
            tag.insert("members".into(), Tag::LongArray(words));
            assert!((codec.decode)(&tag).is_err());
        }
    }
}
