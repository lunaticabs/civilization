//! Observations belong to the player. Looking up instructions never grants progress.
pub(crate) mod catalog;
mod knowledge;
mod ui;
use mod_api::*;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;
pub(crate) use ui::*;

const KEY: &str = "civilization:journal";
const PRACTICE: &str = "civilization:techniques";
// Ranks are monotonic. An inventory update must not demote a successful craft.
type Records = BTreeMap<String, u8>;
#[derive(Default)]
struct Book {
    records: Records,
    practice: BTreeSet<String>,
}
#[derive(PayloadCodec)]
struct Update {
    records: String,
    practice: String,
    first: bool,
}
impl Update {
    fn book(&self) -> Result<Book, String> {
        Ok(Book {
            records: serde_json::from_str(&self.records).map_err(|e| e.to_string())?,
            practice: serde_json::from_str(&self.practice).map_err(|e| e.to_string())?,
        })
    }
}
static DOWN: OnceLock<ToClient<Update>> = OnceLock::new();
pub fn register(r: &mut dyn Registrar) {
    let mut handlers = r.payload_handlers();
    let mut channels = handlers.registrar("2");
    let _ = DOWN.set(channels.play_to_client_typed(PayloadId(KEY.into()), receive));
}
fn receive(msg: Update, ctx: &mut dyn IPayloadContext) -> Result<(), String> {
    let discoveries = ui::sync(msg.book()?, msg.first);
    if discoveries.is_empty() && !msg.first {
        return Ok(());
    }
    // Toast and sound callbacks may re-enter the UI. Release its lock first.
    let Ok(h) = ctx.client_host() else {
        return Ok(());
    };
    if discoveries.is_empty() {
        let _ = h.add_toast(
            ModToast::new(Text::translate("journal.civilization.discovery", vec![]))
                .description(Text::translate("journal.civilization.prompt", vec![]))
                .display_time(3000)
                .token("journal"),
        );
    } else {
        for skill in discoveries {
            let key = format!("journal.civilization.{}", skill.title());
            let _ = h.add_toast(
                ModToast::new(Text::translate(
                    "journal.civilization.node_discovered",
                    vec![],
                ))
                .description(Text::translate(&key, vec![]))
                .display_time(3500)
                .token(key),
            );
        }
        // One short rising fifth per update, even if several nodes light up.
        for (delay, pitch) in [(0, 1.), (3, 1.5)] {
            let sound = SoundPlay::ui("minecraft:block.note_block.pling")
                .with_volume(0.35)
                .with_pitch(pitch);
            let _ = h.play_local_sound(&sound, delay);
        }
    }
    Ok(())
}
enum Progress<'a> {
    Login,
    Seen(Vec<String>),
    Made(&'a str, Option<&'a str>),
    Practice(&'a str),
}

// The same craft can prove a result and a separate treatment.
fn craft_evidence(recipe: &str, id: &str, stack: &ItemStack, mut record: impl FnMut(Progress<'_>)) {
    if recipe == "civilization:whittle_stick" && id == "minecraft:stick" {
        record(Progress::Made(id, None));
    } else if id == "civilization:firewood" {
        record(Progress::Practice("unpack"));
    } else if id.starts_with("civilization:") {
        if catalog::known(id) {
            record(Progress::Made(id, Some("craft")));
        }
        if id == crate::paleo::lighting::TORCH && crate::paleo::lighting::treated(stack) {
            record(Progress::Practice("coat"));
        }
        if crate::paleo::haft::bonded(stack) {
            record(Progress::Practice(&format!("bond/{id}")));
        }
    }
}

pub fn crafted(h: &mut dyn ServerHost, p: PlayerRef, recipe: &str, stack: &ItemStack) {
    craft_evidence(recipe, &stack.item().id(h), stack, |event| {
        update(h, p, event)
    });
}

pub fn login(h: &mut dyn ServerHost, p: PlayerRef) {
    update(h, p, Progress::Login)
}
fn observations<'a>(h: &dyn Host, stacks: impl Iterator<Item = &'a ItemStack>) -> Vec<String> {
    stacks
        .map(|s| s.item().id(h))
        .filter(|id| catalog::known(id))
        .collect()
}
pub fn observe(h: &mut dyn ServerHost, p: PlayerRef, stacks: &[Option<ItemStack>]) {
    let ids = observations(h, stacks.iter().flatten());
    if !ids.is_empty() {
        update(h, p, Progress::Seen(ids))
    }
}
pub fn observe_carcass(h: &mut dyn ServerHost, p: PlayerRef) {
    update(h, p, Progress::Seen(vec!["civilization:carcass".into()]))
}
pub fn master(h: &mut dyn ServerHost, p: PlayerRef, id: &str) {
    result(h, p, id, None)
}
// Events with no new item (e.g. banking a fire) still belong to the actor.
pub fn practice(h: &mut dyn ServerHost, p: PlayerRef, action: &str) {
    update(h, p, Progress::Practice(action))
}
pub fn result(h: &mut dyn ServerHost, p: PlayerRef, id: &str, action: Option<&str>) {
    if catalog::known(id) {
        update(h, p, Progress::Made(id, action))
    }
}
fn update(h: &mut dyn ServerHost, p: PlayerRef, event: Progress<'_>) {
    let Some(data) = p.persistent_data(h) else {
        return;
    };
    let message = commit_update(data, event, |data| p.set_persistent_data(h, data).is_ok());
    if let (Some(tx), Some(message)) = (DOWN.get(), message) {
        let _ = tx.send(h, p, &message);
    }
}

// A client may only see changes that have been saved. A login has no writes.
fn commit_update(
    mut data: Compound,
    event: Progress<'_>,
    save: impl FnOnce(Compound) -> bool,
) -> Option<Update> {
    let login = matches!(event, Progress::Login);
    let message = prepare_update(&mut data, event)?;
    (login || save(data)).then_some(message)
}

// Work on the player's snapshot. A login only resends it. A live event
// produces a message only when the corresponding save has changed.
fn prepare_update(data: &mut Compound, event: Progress<'_>) -> Option<Update> {
    // Horizon carries this sub-compound across player death. Keep unrelated keys intact.
    let mut new_save = Compound::default();
    let saved = match data.get_mut(&"PlayerPersisted".into()) {
        Some(Tag::Compound(saved)) => saved,
        None => &mut new_save,
        _ => return None,
    };
    let mut records: Records = match saved.get(&KEY.into()) {
        Some(Tag::String(s)) => serde_json::from_str(&s.to_string_lossy()).ok()?,
        None => Records::new(),
        _ => return None,
    };
    let mut practice: BTreeSet<String> = match saved.get(&PRACTICE.into()) {
        Some(Tag::String(s)) => serde_json::from_str(&s.to_string_lossy()).ok()?,
        None => BTreeSet::new(),
        _ => return None,
    };
    let login = matches!(event, Progress::Login);
    let first = records.is_empty() && practice.is_empty() && !login;
    let mut changed = false;
    let mut promote = |id: String, rank| {
        let prev = records.entry(id).or_default();
        if *prev < rank {
            *prev = rank;
            changed = true;
        }
    };
    match event {
        Progress::Login => {}
        Progress::Seen(ids) => {
            for id in ids {
                promote(id, 1);
            }
        }
        Progress::Made(id, action) => {
            promote(id.into(), 2);
            if let Some(action) = action {
                changed |= practice.insert(format!("{action}/{id}"));
            }
        }
        Progress::Practice(action) => changed = practice.insert(action.into()),
    }
    if !login && !changed {
        return None;
    }
    let records = serde_json::to_string(&records).ok()?;
    let practice = serde_json::to_string(&practice).ok()?;
    if changed {
        saved.insert(KEY.into(), Tag::String(records.as_str().into()));
        saved.insert(PRACTICE.into(), Tag::String(practice.as_str().into()));
        if !new_save.is_empty() {
            data.insert("PlayerPersisted".into(), Tag::Compound(new_save));
        }
    }
    Some(Update {
        records,
        practice,
        first,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mod_api::{serde_json::json, testing::FakeHost};

    const CORD: &str = "civilization:fiber_cord";

    #[test]
    fn failed_writes_send_nothing_and_a_login_or_duplicate_needs_no_write() {
        let mut stored = Compound::default();
        let event = || Progress::Made(CORD, None);
        assert!(commit_update(stored.clone(), event(), |_| false).is_none());
        let login = commit_update(stored.clone(), Progress::Login, |_| {
            panic!("login wrote data")
        })
        .unwrap();
        assert!(login.book().unwrap().records.is_empty());

        let saved = commit_update(stored.clone(), event(), |data| {
            stored = data;
            true
        })
        .unwrap();
        assert!(saved.first);
        assert!(commit_update(stored.clone(), event(), |_| panic!("duplicate write")).is_none());
        let replay =
            commit_update(stored, Progress::Login, |_| panic!("login wrote data")).unwrap();
        assert_eq!(replay.book().unwrap().records[CORD], 2);
        assert!(!replay.first);
    }

    #[test]
    fn saved_mastery_and_techniques_depend_on_evidence_regardless_of_order_or_repetition() {
        #[derive(Clone, Copy, PartialEq, Debug)]
        enum Step {
            See,
            Spit,
            Plate,
            Bank,
            Login,
        }
        use Step::*;
        const PORK: &str = "minecraft:cooked_porkchop";

        crate::test_sequences(&[See, Spit, Plate, Bank, Login], 5, |steps| {
            let mut save = Compound::default();
            let mut firsts = 0;
            for step in steps {
                let event = match step {
                    See => Progress::Seen(vec![PORK.into()]),
                    Spit => Progress::Made(PORK, Some("spit")),
                    Plate => Progress::Made(PORK, Some("plate")),
                    Bank => Progress::Practice("bank"),
                    Login => Progress::Login,
                };
                let before = save.clone();
                let update = prepare_update(&mut save, event);
                if *step == Login {
                    assert_eq!(save, before, "{steps:?}");
                    assert!(update.is_some(), "{steps:?}");
                } else {
                    assert_eq!(update.is_some(), before != save, "{steps:?}");
                }
                firsts += usize::from(update.is_some_and(|m| m.first));
            }

            let snapshot = prepare_update(&mut save, Progress::Login).unwrap();
            let records: Records = serde_json::from_str(&snapshot.records).unwrap();
            let learned: BTreeSet<String> = serde_json::from_str(&snapshot.practice).unwrap();
            let expected = [
                (Spit, "spit/minecraft:cooked_porkchop"),
                (Plate, "plate/minecraft:cooked_porkchop"),
                (Bank, "bank"),
            ]
            .into_iter()
            .filter(|(step, _)| steps.contains(step))
            .map(|(_, action)| action.to_owned())
            .collect::<BTreeSet<_>>();
            let rank = if steps.contains(&Spit) || steps.contains(&Plate) {
                Some(2)
            } else {
                steps.contains(&See).then_some(1)
            };
            assert_eq!(learned, expected, "{steps:?}");
            assert_eq!(records.get(PORK).copied(), rank, "{steps:?}");
            assert_eq!(records.len(), usize::from(rank.is_some()), "{steps:?}");
            assert_eq!(
                firsts,
                usize::from(steps.iter().any(|s| *s != Login)),
                "{steps:?}"
            );
            assert!(!snapshot.first, "{steps:?}");
        });
    }

    #[test]
    fn inventory_updates_preserve_mastery_while_adding_new_finds() {
        let mut data = Compound::default();
        let made = prepare_update(&mut data, Progress::Made(CORD, Some("craft"))).unwrap();
        assert!(made.first);
        assert!(prepare_update(&mut data, Progress::Seen(vec![CORD.into()])).is_none());

        let found = Progress::Seen(vec!["minecraft:stick".into(), CORD.into()]);
        let sync = prepare_update(&mut data, found).unwrap();
        assert!(!sync.first);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&sync.records).unwrap(),
            json!({"civilization:fiber_cord": 2, "minecraft:stick": 1})
        );
        let login = prepare_update(&mut data, Progress::Login).unwrap();
        assert_eq!(login.records, sync.records);
        assert_eq!(login.practice, made.practice);
        assert!(!login.first);
    }

    #[test]
    fn a_new_technique_for_an_already_mastered_item_is_saved_once() {
        let mut data = Compound::default();
        let pork = "minecraft:cooked_porkchop";
        prepare_update(&mut data, Progress::Made(pork, Some("spit"))).unwrap();
        let plate = || Progress::Made(pork, Some("plate"));
        prepare_update(&mut data, plate()).unwrap();
        assert!(prepare_update(&mut data, plate()).is_none());
        let login = prepare_update(&mut data, Progress::Login).unwrap();
        assert_eq!(
            serde_json::from_str::<BTreeSet<String>>(&login.practice).unwrap(),
            BTreeSet::from([
                "plate/minecraft:cooked_porkchop".into(),
                "spit/minecraft:cooked_porkchop".into()
            ])
        );
    }

    #[test]
    fn legacy_journals_keep_other_player_data_when_adding_a_technique() {
        let mut data = Compound::from([(
            "PlayerPersisted".into(),
            Tag::compound([
                (
                    "civilization:journal",
                    Tag::String(r#"{"minecraft:stick":1}"#.into()),
                ),
                ("other:progress", Tag::Int(42)),
            ]),
        )]);
        let sync = prepare_update(&mut data, Progress::Practice("bank")).unwrap();
        assert!(!sync.first);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&sync.records).unwrap(),
            json!({"minecraft:stick": 1})
        );
        assert!(prepare_update(&mut data, Progress::Practice("bank")).is_none());
        let Tag::Compound(saved) = &data[&"PlayerPersisted".into()] else {
            panic!()
        };
        assert_eq!(saved[&"other:progress".into()], Tag::Int(42));
        let Tag::String(actions) = &saved[&"civilization:techniques".into()] else {
            panic!("techniques must be stored as JSON")
        };
        assert_eq!(
            serde_json::from_str::<Vec<String>>(&actions.to_string_lossy()).unwrap(),
            ["bank"]
        );
    }

    #[test]
    fn unreadable_progress_is_never_overwritten() {
        for (key, value) in [
            ("civilization:journal", Tag::String("{".into())),
            ("civilization:techniques", Tag::Int(1)),
        ] {
            let mut data =
                Compound::from([("PlayerPersisted".into(), Tag::compound([(key, value)]))]);
            let original = data.clone();
            assert!(prepare_update(&mut data, Progress::Made(CORD, None)).is_none());
            assert_eq!(data, original);
        }
    }

    fn data_pack_files() -> Vec<(String, Vec<u8>)> {
        let mut host = FakeHost::new();
        let mut files = vec![];
        crate::Mod.data_pack_files(&mut host, &mut DataPackFilesEvent { files: &mut files });
        files
    }

    #[test]
    fn vanilla_recipes_cannot_bypass_early_crafting() {
        let files = data_pack_files();
        for name in ["furnace", "torch", "soul_torch", "fishing_rod"] {
            let (_, recipe) = files
                .iter()
                .find(|(path, _)| path == &format!("recipe/minecraft:{name}"))
                .unwrap_or_else(|| panic!("missing recipe override for {name}"));
            let rule: mod_api::serde_json::Value = mod_api::serde_json::from_slice(recipe).unwrap();
            assert_eq!(
                rule["type"], "civilization:disabled_cooking_station",
                "{name}"
            );
        }
    }

    #[test]
    fn vanilla_fishing_has_no_treasure_pool() {
        let files = data_pack_files();
        let (_, treasure) = files
            .iter()
            .find(|(path, _)| path == "loot_table/minecraft:gameplay/fishing/treasure")
            .unwrap();
        let table: mod_api::serde_json::Value = mod_api::serde_json::from_slice(treasure).unwrap();
        assert!(table["pools"].as_array().unwrap().is_empty());
    }

    #[test]
    fn the_journal_does_not_add_world_recipes() {
        assert!(
            !data_pack_files()
                .iter()
                .any(|(path, _)| path.starts_with("recipe/civilization:"))
        );
    }
}

#[cfg(test)]
mod headless;
#[cfg(test)]
pub(crate) use headless::TestUpdates;
