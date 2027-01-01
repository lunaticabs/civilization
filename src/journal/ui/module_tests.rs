use super::progression_tests::{full_tree, notes};
use super::*;
use crate::test_world::{ALICE, BOB, TestWorld};

#[test]
fn inventory_shortcuts_require_a_known_hover_except_for_the_survival_journal_key() {
    use mod_api::{ClientSession, Host, prelude::*, testing::FakeHost};
    struct Inventory(FakeHost, Option<ItemKey>, &'static str);
    impl Host for Inventory {
        fn backend(&self) -> Option<mod_api::BackendRef<'_>> {
            self.0.backend()
        }
    }
    mod_api::impl_host_areas!(Inventory, except(items));
    impl ItemsHost for Inventory {
        fn item_key(&self, _: &Identifier) -> Option<ItemKey> {
            None
        }
    }
    impl ClientHost for Inventory {}
    mod_api::impl_client_host_areas!(Inventory, except(screens, services, config));
    impl ScreensClientHost for Inventory {
        fn screen_hovered_item(&self) -> Option<ItemKey> {
            self.1
        }
    }
    impl ServicesClientHost for Inventory {
        fn client_session(&self) -> &dyn ClientSession {
            self
        }
    }
    impl ClientSession for Inventory {
        fn client_language(&self) -> Option<String> {
            Some(self.2.into())
        }
    }
    impl ConfigClientHost for Inventory {
        fn translate(&self, _: &str) -> Option<String> {
            Some(self.2.into())
        }
    }
    let (host, [hearth, unseen]) = crate::test_items([HEARTH, "minecraft:flint"]);
    let mut h = Inventory(host, None, "en_us");
    let mut j = full_tree();
    j.book.records.remove("minecraft:flint");
    j.open = false;
    for (screen, key, repeat) in [
        ("inventory", "r", false),
        ("inventory", "j", true),
        ("creative", "j", false),
        ("inventory", "e", false),
    ] {
        assert!(!j.key_at(&h, screen, [0.; 2], key, repeat, 0));
    }
    h.1 = Some(unseen);
    assert!(!j.key_at(&h, "inventory", [0.; 2], "u", false, 0));
    h.1 = None;
    assert!(j.key_at(&h, "inventory", [0.; 2], "key.keyboard.j", false, 0));
    assert!(j.open);
    h.1 = Some(hearth);
    h.2 = "zh_cn";
    for (key, uses) in [("r", false), ("u", true)] {
        j.open = false;
        assert!(j.key_at(&h, "creative", [0.; 2], key, false, 0));
        assert_eq!((j.selected, j.uses), (index(HEARTH), uses));
        assert_eq!(j.aliases[index(HEARTH).unwrap()], "zh_cn");
    }
}

fn press(j: &mut Journal, key: &str, repeat: bool) {
    let host = mod_api::testing::FakeHost::new();
    assert!(j.key_at(&host, "inventory", [0.; 2], key, repeat, 0));
}

#[test]
fn a_raw_material_opens_its_uses_without_revealing_hidden_alternatives() {
    let hammer = "civilization:quartzite_pebble";
    let flake = "civilization:flint_flake";
    let mut j = notes(&["minecraft:flint", hammer], &[flake], &[]);
    let i = index(hammer).unwrap();
    j.apply(Action::Tab(Tab::All), false);
    assert_eq!(j.nav.tab, Tab::Mine);
    j.apply(Action::Select(i), false);
    assert!(j.uses);
    assert_eq!(j.choices().len(), 1);
    let choice = j.choices()[0];
    assert!(choice.related(flake, false));
    let host = mod_api::testing::FakeHost::new();
    j.hits.push(([1., 2., 12., 16.], Action::Link(i, 1, 2)));
    assert!(j.click_at(&host, [1., 2.], 1, 0));
    assert_eq!(j.selected, Some(i));
    assert_eq!(choice.inputs[1].ids[j.alternatives[1]], hammer);
    j.hits.push((
        [1., 2., 12., 16.],
        Action::Link(index(flake).unwrap(), 0, 1),
    ));
    assert!(j.click_at(&host, [1., 2.], 2, 0));
    assert_eq!(j.selected, Some(i));
    assert!(j.click_at(&host, [1., 2.], 1, 0));
    assert_eq!(j.selected, index(flake));
    assert!(!j.uses);
}

#[test]
fn a_skill_link_requires_the_right_ingredient_or_technique_even_with_full_mastery() {
    let j = full_tree();
    let route = |topic: &str, product: &str| {
        j.guides
            .iter()
            .copied()
            .find(|g| {
                g.topic == topic
                    && (product.is_empty()
                        || g.recipe()
                            .is_some_and(|m| m.outputs[0].has(&format!("civilization:{product}"))))
            })
            .unwrap_or_else(|| panic!("{topic} {product}"))
    };
    let guide = |topic| route(topic, "");
    let blade = route("shape", "flint_blade");
    let stick = guide("whittle");
    let cord = guide("cord");
    let fire = guide("drill");
    let knife = route("haft", "flint_knife");
    let spear = route("haft", "flint_spear");
    let robe = route("sew", "hide_robe");
    for (from, to, reason) in [
        (blade, cord, None),
        (blade, stick, None),
        (blade, knife, Some("head")),
        (stick, knife, Some("handle")),
        (stick, guide("scrape"), None),
        (stick, guide("rod"), Some("stick")),
        (stick, guide("lamp"), None),
        (cord, fire, Some("spin")),
        (cord, guide("spark"), None),
        (cord, guide("snare"), Some("snare")),
        (cord, guide("hunt"), None),
        (cord, guide("shelter"), Some("frame")),
        (cord, guide("hide_mat"), Some("mat")),
        (cord, route("kit", "grass_cloak"), Some("weave")),
        (cord, guide("rod"), Some("line")),
        (cord, guide("spearfish"), None),
        (cord, guide("torch"), Some("bundle")),
        (cord, guide("lamp"), None),
        (fire, guide("coat"), None),
        (fire, guide("brand"), Some("flame")),
        (fire, guide("process"), Some("process")),
        (fire, guide("scrape"), None),
        (knife, guide("hunt"), None),
        (spear, guide("hunt"), Some("spear")),
        (knife, guide("spearfish"), None),
        (spear, guide("spearfish"), Some("spear")),
        (knife, guide("butcher"), Some("dress")),
        (spear, guide("butcher"), None),
        (knife, route("bond", "flint_knife"), Some("joint")),
        (knife, route("bond", "obsidian_knife"), None),
        (knife, guide("scrape"), Some("scrape")),
        (spear, guide("scrape"), None),
        (knife, route("sew", "bone_needle"), Some("knife")),
        (guide("snare"), guide("butcher"), None),
        (guide("hunt"), guide("butcher"), Some("game")),
        (
            route("butcher", "bone"),
            route("sew", "bone_needle"),
            Some("bone"),
        ),
        (
            route("butcher", "animal_fat"),
            route("lamp", ""),
            Some("fat"),
        ),
        (route("butcher", "sinew"), robe, Some("sinew")),
        (route("butcher", "raw_hide"), robe, Some("hide")),
        (route("butcher", "bone"), robe, None),
    ] {
        assert_eq!(from.contributes_to(to), reason, "{from:?} -> {to:?}");
    }
}

#[test]
fn keyboard_navigation_wraps_once_and_search_consumes_the_first_escape() {
    let mut j = Journal::test_catalog();
    j.open = true;
    press(&mut j, "right", false);
    assert_eq!((j.selected, j.method), (None, 0));
    j.select(index(HEARTH), true);
    let last = j.choices().len() - 1;
    assert!(last > 0);
    press(&mut j, "left", false);
    assert_eq!(j.method, last);
    press(&mut j, "right", true);
    assert_eq!(j.method, last);
    press(&mut j, "right", false);
    assert_eq!(j.method, 0);
    press(&mut j, "r", false);
    assert!(!j.uses);
    press(&mut j, "u", false);
    assert!(j.uses);
    j.apply(Action::Demo(demo::Lesson::Fire), false);
    press(&mut j, "escape", true);
    assert!(j.player.is_some());
    j.scroll_at([0.; 2], -1.);
    assert_eq!(j.method, 0);
    press(&mut j, "escape", false);
    assert!(j.open && j.player.is_none());
    j.apply(Action::Search, false);
    press(&mut j, "escape", false);
    assert!(j.open && !j.typing);
    press(&mut j, "escape", true);
    assert!(j.open);
    press(&mut j, "escape", false);
    assert!(!j.open);
}

#[test]
fn fill_uses_the_open_answer_and_preferred_materials_without_teaching_the_result() {
    let head = "civilization:flint_spearhead";
    let result = "civilization:flint_spear";
    let mut j = notes(
        &[head, "civilization:hardened_handle", "civilization:sinew"],
        &[],
        &[],
    );
    let guide = j.guides.iter().position(|g| g.topic == "haft").unwrap();
    j.apply(Action::Guide(guide), false);
    assert!(j.fill_recipe(false).is_none());
    j.apply(Action::Answer, false);
    assert!(j.fill_recipe(true).is_none());
    let (recipe, slots) = j.fill_recipe(false).unwrap();
    assert!(recipe.related(result, false));
    assert_eq!(
        recipe.inputs[1].ids[slots[1]],
        "civilization:hardened_handle"
    );
    assert_eq!(recipe.inputs[2].ids[slots[2]], "civilization:sinew");
    assert!(!j.book.has(result));

    let mut j = Journal::test_catalog();
    j.open = true;
    j.select(index(head), false);
    assert!(j.fill_recipe(false).is_none()); // Knapping is not a crafting-grid recipe.
    j.select(index(result), false);
    let link = Action::Link(index("minecraft:stick").unwrap(), 1, 3);
    j.hits.push(([1., 2., 12., 16.], link));
    assert!(j.click_at(&mod_api::testing::FakeHost::new(), [1., 2.], 1, 0));
    let (recipe, slots) = j.fill_recipe(false).unwrap();
    assert_eq!(
        recipe.inputs[1].ids[slots[1]],
        "civilization:hardened_handle"
    );
}

#[test]
fn enter_follows_the_selected_route_and_backspace_restores_it() {
    let mut j = full_tree();
    j.apply(Action::Node(Skill::Fire), false);
    press(&mut j, "right", false);
    assert_eq!(j.nav.route, 1);
    let guide = j.routes()[1];
    press(&mut j, "enter", false);
    assert_eq!((j.nav.tab, j.nav.guide), (Tab::Clues, guide));
    press(&mut j, "backspace", false);
    assert_eq!(
        (j.nav.tab, j.nav.node, j.nav.route),
        (Tab::Tree, Some(Skill::Fire), 1)
    );
    press(&mut j, "down", false);
    assert_eq!((j.nav.node, j.nav.route), (Some(Skill::Keep), 0));
    press(&mut j, "up", false);
    assert_eq!(j.nav.node, Some(Skill::Fire));
}

#[test]
fn wrapping_keeps_words_and_chinese_punctuation_with_their_text() {
    let mut paper = tests::Paper::default();
    let page = Page {
        d: &mut paper,
        mouse: [0.; 2],
        hits: vec![],
    };
    for (text, example, separator) in [
        ("石片打制，敲击石核。", "石片打制", ""),
        ("Use wood or sticks", "Use wood", " "),
    ] {
        let width = page.d.text_width(example);
        assert_eq!(page.fit(example, width), example);
        if text.is_ascii() {
            let shortened = page.fit(text, width);
            assert!(shortened.starts_with("Use"));
            assert_eq!(page.d.text_width(&shortened), width);
        }
        assert_eq!(page.wrap(example, width), [example]);
        let lines = page.wrap(text, width);
        assert_eq!(lines.join(separator), text);
        for line in lines {
            assert!(page.d.text_width(&line) <= width);
            assert!(!line.is_empty() && !line.starts_with(['，', '。']));
        }
    }
}

#[test]
fn the_grid_owns_the_wheel_only_inside_its_left_and_top_inclusive_bounds() {
    let mut j = Journal::test_catalog();
    j.names = entries().iter().map(|e| e.name.to_owned()).collect();
    j.icons = vec![None; entries().len()];
    j.select(index(HEARTH), true);
    let lang = tests::Lang(mod_api::serde_json::json!({"journal.civilization.search":"Find"}));
    let first_tile = |j: &mut Journal| {
        let mut paper = tests::Paper::default();
        let mut page = Page {
            d: &mut paper,
            mouse: [-1.; 2],
            hits: vec![],
        };
        j.draw_grid(&lang, &mut page, [10., 20., 320., 230.]);
        let index = page
            .hits
            .iter()
            .find_map(|(_, a)| match a {
                Action::Select(i) => Some(*i),
                _ => None,
            })
            .unwrap();
        assert!(paper.labels.iter().any(|label| label == "Find"));
        index
    };
    let first = first_tile(&mut j);
    let [x, y, w, h] = j.grid.bounds;
    assert!(!j.scroll_at([x + w, y], -1.));
    j.open = true;
    assert!(j.scroll_at([x, y], -1.));
    assert!(first_tile(&mut j) > first);
    assert!(j.scroll_at([x + w - 1., y + h - 1.], 1.));
    assert_eq!(first_tile(&mut j), first);
    assert_eq!(j.method, 0);
    j.scroll_at([x + w, y], -1.);
    assert_eq!(j.method, 1);
    j.scroll_at([x + w, y], 0.);
    assert_eq!(j.method, 1);
    j.scroll_at([x, y + h], 1.);
    assert_eq!(j.method, 0);
}

#[test]
fn scrolling_an_answer_changes_pages_and_scrolling_the_list_switches_questions() {
    let mut j = notes(
        &[HEARTH, "minecraft:flint", "civilization:plant_fiber"],
        &[],
        &["bank"],
    );
    j.apply(Action::Tab(Tab::Clues), false);
    assert!(!j.guides[j.nav.guide].done);
    j.apply(Action::Answer, false);
    let first = j.nav.guide;
    j.text_pages = 3;
    j.hits.push(([10., 20., 30., 40.], Action::Guide(first)));
    j.scroll_at([41., 22.], -1.);
    assert_eq!((j.nav.guide, j.nav.text_page), (first, 1));
    j.scroll_at([11., 22.], -1.);
    assert_ne!(j.nav.guide, first);
    assert!(!j.nav.expanded);
    assert_eq!(j.nav.text_page, 0);
}

#[test]
fn sync_marks_only_new_or_improved_records_and_keeps_a_visible_selection() {
    let mut j = Journal::default();
    let flint = "minecraft:flint";
    let cord = "civilization:fiber_cord";
    let wood = "civilization:firewood";
    let i = index(cord).unwrap();
    let w = index(wood).unwrap();
    j.sync(notes(&[flint, cord], &[], &[]).book, false);
    assert!(j.recent.is_empty());
    j.show();
    j.select(Some(i), false);
    assert_eq!(j.rank(i), "seen");
    let update = || notes(&[flint, wood], &[cord], &[]).book;
    j.sync(update(), false);
    assert_eq!(j.selected, Some(i));
    assert_eq!(j.rank(i), "master");
    assert_eq!(j.recent, std::collections::BTreeSet::from([i, w]));
    j.apply(Action::Select(w), false);
    j.sync(update(), false);
    assert_eq!(j.selected, Some(w));
    assert_eq!(j.recent, std::collections::BTreeSet::from([i]));
    j.sync(notes(&[flint], &[], &[]).book, false);
    assert_eq!(j.selected, index(flint));
    assert!(j.history.is_empty());
}

#[test]
fn a_reordered_question_keeps_its_answer_until_the_action_is_completed() {
    let fiber = "civilization:plant_fiber";
    let cord = "civilization:fiber_cord";
    let mut j = notes(&[fiber], &[], &[]);
    let i = j.guides.iter().position(|g| g.topic == "cord").unwrap();
    j.apply(Action::Guide(i), false);
    j.apply(Action::Answer, false);
    let answer = j.guides[j.nav.guide];
    let seen = &[fiber, "minecraft:flint", "civilization:firewood"];
    j.sync(notes(seen, &[], &[]).book, false);
    assert_eq!(j.guides[j.nav.guide], answer);
    assert!(j.nav.expanded);
    j.sync(notes(seen, &[cord], &[]).book, false);
    assert!(!j.nav.expanded);
    assert!(!j.guides[j.nav.guide].done);
    assert_eq!(j.nav.text_page, 0);
}

#[test]
fn inventory_to_clue_to_mastery_syncs_once_and_login_does_not_repeat_it() {
    let mut world = TestWorld::new(0);
    world.join(ALICE);
    world.join(BOB);
    let deliver = |world: &mut TestWorld, client: &mut Journal, first| {
        let messages = world.take_updates(ALICE);
        assert_eq!(messages.len(), 1);
        let msg = &messages[0];
        assert_eq!(msg.first, first);
        client.sync(msg.book().unwrap(), msg.first)
    };
    let mut client = Journal::default();
    world.login(ALICE);
    assert!(deliver(&mut world, &mut client, false).is_empty());
    world.give(ALICE, 0, "civilization:plant_fiber", 2);
    world.observe(ALICE);
    assert!(deliver(&mut world, &mut client, true).is_empty());
    assert!(
        client
            .guides
            .iter()
            .any(|g| g.topic == "cord" && g.ready && !g.done)
    );
    let cord = "civilization:fiber_cord";
    world.give(BOB, 0, cord, 1);
    world.observe(BOB);
    assert_eq!(world.rank(BOB, cord), 1);
    assert!(!world.mastered(BOB, "skill.cord"));

    let product = ItemStack::of(world.key(cord));
    world.crafted(ALICE, cord, &product);
    assert_eq!(deliver(&mut world, &mut client, false), [Skill::Cord]);
    world.crafted(ALICE, cord, &product);
    assert!(world.take_updates(ALICE).is_empty());
    world.reload();
    assert!(world.take_updates(BOB).is_empty());
    world.login(ALICE);
    let mut reopened = Journal::default();
    assert!(deliver(&mut world, &mut reopened, false).is_empty());
    assert!(reopened.guides.iter().any(|g| g.topic == "cord" && g.done));
    assert_eq!(world.rank(BOB, cord), 1);
}
