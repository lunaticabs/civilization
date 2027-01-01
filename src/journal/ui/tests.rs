use super::*;

pub(super) struct Lang(pub(super) mod_api::serde_json::Value);
impl mod_api::Host for Lang {}
mod_api::impl_host_areas!(Lang);
impl ClientHost for Lang {}
mod_api::impl_client_host_areas!(Lang, except(config, client_input));
impl mod_api::prelude::ClientInputClientHost for Lang {
    fn millis(&self) -> u64 {
        0
    }
}
impl mod_api::prelude::ConfigClientHost for Lang {
    fn translate(&self, key: &str) -> Option<String> {
        Some(
            self.0[key]
                .as_str()
                .unwrap_or_else(|| panic!("missing {key}"))
                .to_owned(),
        )
    }
}

#[derive(Default)]
pub(super) struct Paper {
    pub(super) labels: Vec<String>,
    fills: Vec<Rect>,
    clips: Vec<Rect>,
}

fn contains([x, y, w, h]: Rect, [u, v, a, b]: Rect) -> bool {
    x <= u && y <= v && x + w >= u + a && y + h >= v + b
}

fn center([x, y, w, h]: Rect) -> [f32; 2] {
    [x + w / 2., y + h / 2.]
}

impl DrawContext for Paper {
    fn text_width(&self, s: &str) -> f32 {
        s.chars()
            .map(|ch| if ch.is_ascii() { 6. } else { 9. })
            .sum()
    }
    fn text(&mut self, s: &str, _: [f32; 2], _: u32, _: bool) {
        self.labels.push(s.to_owned());
    }
    fn text_scaled(&mut self, s: &str, _: [f32; 2], _: u32, _: bool, _: f32) {
        self.labels.push(s.to_owned());
    }
    fn fill(&mut self, [x, y, w, h]: Rect, color: u32) {
        if color >> 24 != 0xff {
            return;
        }
        let (mut left, mut top, mut right, mut bottom) = (x, y, x + w, y + h);
        for &[u, v, a, b] in &self.clips {
            left = left.max(u);
            top = top.max(v);
            right = right.min(u + a);
            bottom = bottom.min(v + b);
        }
        if right > left && bottom > top {
            self.fills.push([left, top, right - left, bottom - top]);
        }
    }
    fn request_cursor(&mut self, _: mod_api::CursorShape) {}
    fn push_clip(&mut self, rect: Rect) -> Result<(), mod_api::GuiClipRefusal> {
        self.clips.push(rect);
        Ok(())
    }
    fn pop_clip(&mut self) -> Result<(), mod_api::GuiClipRefusal> {
        self.clips.pop().expect("unmatched pop_clip");
        Ok(())
    }
}

pub(super) fn check_targets(hits: &[(Rect, Action)], bounds: Rect) {
    for (n, &(rect @ [x, y, w, h], _)) in hits.iter().enumerate() {
        assert!(
            w > 0. && h > 0. && contains(bounds, rect),
            "invalid hit {rect:?} in {bounds:?}"
        );
        for &(other @ [u, v, a, b], _) in &hits[..n] {
            assert!(
                x + w <= u || u + a <= x || y + h <= v || v + b <= y,
                "overlapping targets {rect:?} and {other:?}"
            );
        }
    }
}

#[test]
fn reading_does_not_grant_items_or_mastery() {
    let mut j = Journal::default();
    j.show();
    assert!(j.visible().is_empty());
    j.debug = true;
    j.apply(Action::Tab(Tab::All), false);
    assert_eq!(j.visible().len(), entries().len());
    let axe = index("civilization:flint_axe_head").unwrap();
    j.jump(axe);
    assert_eq!(j.rank(axe), "unknown");
    assert!(j.book.records.is_empty());
}
#[test]
fn navigation_returns_to_the_same_hearth_method() {
    let mut j = Journal::test_catalog();
    let fire = index("civilization:hearth").unwrap();
    j.select(Some(fire), true);
    j.turn(4);
    j.jump(index("civilization:griddle").unwrap());
    j.apply(Action::Back, false);
    assert_eq!((j.selected, j.uses, j.method), (Some(fire), true, 4));
}
#[test]
fn uses_show_the_selected_tool_and_offer_other_tools() {
    let mut j = Journal::test_catalog();
    j.select(index("civilization:quartzite_pebble"), true);
    assert_eq!(j.alternatives[1], 1);
    j.apply(Action::Link(0, 1, 2), true);
    assert_eq!(j.alternatives[1], 0);
    j.turn(1);
    assert_eq!(j.alternatives[1], 1);
}

fn chinese() -> Lang {
    Lang(
        mod_api::serde_json::from_slice(include_bytes!(
            "../../../assets/civilization/lang/zh_cn.json"
        ))
        .unwrap(),
    )
}

fn draw(j: &mut Journal, [width, height]: [f32; 2]) -> Vec<(Rect, Action)> {
    let mut paper = Paper::default();
    let mut page = Page {
        d: &mut paper,
        mouse: [-1., -1.],
        hits: vec![],
    };
    j.draw(&chinese(), &mut page, [width, height], false);
    let hits = page.hits;
    assert!(paper.clips.is_empty(), "unclosed clip on {:?}", j.nav.tab);
    let frame = [3., 3., width - 6., height - 6.];
    let window = [6., 6., width - 12., height - 12.];
    assert!(paper.fills.contains(&frame), "missing frame {frame:?}");
    assert!(paper.fills.contains(&window), "missing page {window:?}");
    check_targets(&hits, window);
    for &(rect, action) in &hits {
        if matches!(action, Action::Tab(_) | Action::Close)
            || (matches!(action, Action::Select(_)) && !j.in_field())
        {
            // A button or clipped tile must be visible at its hit location.
            // Unrelated decoration can be emitted at any point in the frame.
            let visible = paper.fills.iter().rev().find(|r| contains(**r, rect));
            assert_eq!(
                visible,
                Some(&rect),
                "covered or mismatched target on {:?}",
                j.nav.tab
            );
        }
    }
    hits
}

fn filled_journal() -> Journal {
    let ids = entries().iter().map(|e| e.id.as_str()).collect::<Vec<_>>();
    let mut j = progression_tests::notes(&ids, &[], &[]);
    j.names = entries().iter().map(|e| e.name.to_owned()).collect();
    j.icons = vec![None; ids.len()];
    j
}

#[test]
fn clue_pages_skip_completed_methods_and_wrap_in_both_directions() {
    let mut j = filled_journal();
    let lang = chinese();
    j.book.records.insert("civilization:fiber_cord".into(), 2);
    j.show();
    j.apply(Action::Tab(Tab::Clues), false);
    let questions: Vec<_> = j
        .guides
        .iter()
        .enumerate()
        .filter_map(|(i, g)| (!g.done).then_some(i))
        .collect();
    assert!(questions.len() < j.guides.len());
    let mut shown = vec![];
    let mut previous = None;
    for _ in 0..questions.len() {
        j.hits = draw(&mut j, [384., 256.]);
        let mut links: Vec<_> = j
            .hits
            .iter()
            .filter_map(|&(rect, a)| match a {
                Action::Guide(i) => Some((rect, i)),
                _ => None,
            })
            .collect();
        // Read top to bottom, then left to right across the two page controls.
        links.sort_by(|(a, _), (b, _)| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
        let [rows @ .., back, next] = links.as_slice() else {
            panic!("missing page controls")
        };
        assert_eq!(rows[0].1, j.nav.guide);
        assert_eq!(
            Some(back.1),
            previous.or_else(|| questions.chunks(rows.len()).last().map(|p| p[0]))
        );
        previous = Some(j.nav.guide);
        shown.extend(rows.iter().map(|row| row.1));
        assert!(j.click_at(&lang, center(next.0), 0, 0));
        if j.nav.guide == questions[0] {
            break;
        }
    }
    assert_eq!(shown, questions);
    j.turn(-1);
    assert_eq!(Some(&j.nav.guide), questions.last());
    j.turn(1);
    assert_eq!(j.nav.guide, questions[0]);
}

#[test]
fn revealing_a_knapping_answer_only_links_materials_the_player_has_seen() {
    let lang = chinese();
    let flint = "minecraft:flint";
    let mut j = progression_tests::notes(&[flint, "civilization:obsidian_shard"], &[], &[]);
    j.names = entries().iter().map(|e| e.id.clone()).collect();
    j.icons = vec![None; entries().len()];
    let guide = j
        .guides
        .iter()
        .position(|g| g.topic == "edge" && g.related(flint))
        .unwrap();
    j.apply(Action::Guide(guide), false);
    let g = j.guides[guide];
    let hammers = &g.recipe().unwrap().inputs[1];
    assert_eq!(
        hammers.ids[j.preferred(hammers)],
        "civilization:quartzite_pebble"
    );
    assert!(j.guide_title(&lang, g).contains(flint));
    assert!(
        !j.guide_text(&lang, g, "hint")
            .contains("civilization:flint_flake")
    );
    let links = |j: &mut Journal| {
        draw(j, [384., 256.])
            .into_iter()
            .filter_map(|(_, a)| match a {
                Action::Select(i) => Some(i),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert!(links(&mut j).is_empty());
    j.apply(Action::Answer, false);
    assert!(
        j.guide_text(&lang, g, "answer")
            .contains("civilization:flint_flake")
    );
    assert_eq!(links(&mut j), [index(flint).unwrap()]);
    assert_eq!(j.book.count(), 2);
    j.book
        .records
        .insert("civilization:obsidian_flake".into(), 2);
    j.show();
    assert_eq!(j.guide_title(&lang, g), tr(&lang, "guide.edge.title"));
}

#[test]
fn familiar_tinder_changes_the_answer_but_never_the_initial_hint() {
    use crate::{
        hearth::NEST,
        tinder::{AMADOU, FLUFF, PUNK},
    };
    let lang = chinese();
    let board = "civilization:fireboard";
    let pyrite = "civilization:pyrite";
    for (seen, topic, answer, material) in [
        (&[HEARTH][..], "ignite", "ignite", FLUFF),
        (&[HEARTH, PUNK], "ignite", "spark_punk", PUNK),
        (&[pyrite, AMADOU], "spark", "spark_amadou", AMADOU),
        (&[pyrite, AMADOU, FLUFF], "spark", "spark", FLUFF),
        (&[board, NEST], "drill", "drill_nest", NEST),
        (&[board, NEST, FLUFF], "drill", "drill", FLUFF),
    ] {
        let j = progression_tests::notes(seen, &[], &[]);
        let g = *j.guides.iter().find(|g| g.topic == topic).unwrap();
        assert_eq!(
            j.guide_text(&lang, g, "hint"),
            tr(&lang, &format!("guide.{topic}.hint"))
        );
        assert_eq!(
            j.guide_text(&lang, g, "answer"),
            tr(&lang, &format!("guide.{answer}.answer"))
        );
        let choices = &g.recipe().unwrap().inputs[2];
        assert_eq!(choices.ids[j.preferred(choices)], material);
    }
}

#[test]
fn journal_tabs_and_tree_details_keep_the_maximum_window() {
    let mut j = filled_journal();
    j.debug = true;
    for screen in [[320., 240.], [384., 256.], [640., 360.]] {
        for tab in [Tab::Mine, Tab::Clues, Tab::Tree, Tab::All] {
            j.apply(Action::Tab(tab), false);
            let hits = draw(&mut j, screen);
            assert_eq!(
                hits.iter()
                    .filter(|(_, a)| matches!(a, Action::Tab(_)))
                    .count(),
                4
            );
            if tab == Tab::Tree {
                j.apply(Action::Node(j.nav.node.unwrap()), false);
                draw(&mut j, screen);
            }
        }
    }
}

fn tiles(j: &mut Journal, screen: [f32; 2]) -> Vec<usize> {
    let mut tiles: Vec<_> = draw(j, screen)
        .into_iter()
        .filter_map(|(r, a)| match a {
            Action::Select(i) => Some((r, i)),
            _ => None,
        })
        .collect();
    // Reading order comes from screen coordinates, not registration order.
    tiles.sort_by(|(a, _), (b, _)| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0])));
    tiles.into_iter().map(|(_, i)| i).collect()
}

#[test]
fn rendered_tabs_clipped_tiles_and_close_receive_the_players_click() {
    let lang = chinese();
    for screen in [[320., 240.], [385., 257.], [640., 360.]] {
        for debug in [false, true] {
            let mut j = filled_journal();
            j.debug = debug;
            for tab in [Tab::Clues, Tab::Tree, Tab::All, Tab::Mine] {
                j.hits = draw(&mut j, screen);
                let target = j
                    .hits
                    .iter()
                    .find(|(_, a)| matches!(a, Action::Tab(t) if *t == tab));
                if tab == Tab::All && !debug {
                    assert!(target.is_none());
                    continue;
                }
                let at = center(target.unwrap().0);
                assert!(j.click_at(&lang, at, 0, 0));
                assert_eq!(j.nav.tab, tab, "{screen:?}");
            }
            draw(&mut j, screen);
            j.grid.scroll(0.5);
            j.hits = draw(&mut j, screen);
            let (tile, item) = j
                .hits
                .iter()
                .filter_map(|&(r, a)| match a {
                    Action::Select(i) => Some((r, i)),
                    _ => None,
                })
                .max_by(|(a, _), (b, _)| a[1].total_cmp(&b[1]))
                .unwrap();
            assert_ne!(j.selected, Some(item));
            assert!(j.click_at(&lang, center(tile), 0, 0));
            assert_eq!(j.selected, Some(item));
            j.hits = draw(&mut j, screen);
            let close = j
                .hits
                .iter()
                .find(|(_, a)| matches!(a, Action::Close))
                .unwrap()
                .0;
            assert!(j.click_at(&lang, center(close), 0, 0));
            assert!(!j.open);
        }
    }
}

#[test]
fn scrolling_the_grid_keeps_the_record_and_reaches_every_item_without_wrapping() {
    let mut j = filled_journal();
    let screen = [384., 256.];
    let all = j.visible();
    let first = tiles(&mut j, screen);
    assert_eq!(first, all[..15]);
    j.recent.insert(all[3]);
    let record = (j.selected, j.uses, j.method);
    j.grid.scroll(-1.);
    assert_eq!(tiles(&mut j, screen), first);

    let mut shown = first;
    while shown.len() < all.len() {
        assert!(j.grid.key("down"));
        let next = tiles(&mut j, screen);
        // Each scroll retains four of the five rows.
        assert_eq!(next[..12], shown[shown.len() - 12..]);
        assert!(next.len() > 12);
        shown.extend(&next[12..]);
    }
    assert_eq!(shown, all);
    let last = tiles(&mut j, screen);
    j.grid.scroll(100.);
    assert_eq!(tiles(&mut j, screen), last);
    assert_eq!((j.selected, j.uses, j.method), record);
    assert!(j.recent.contains(&all[3]));
    j.grid.key("home");
    assert_eq!(tiles(&mut j, screen), all[..15]);
    j.grid.key("end");
    assert_eq!(tiles(&mut j, screen), last);
}

#[test]
fn dragging_the_scrollbar_only_exposes_clicks_inside_the_grid() {
    let mut j = filled_journal();
    let screen = [384., 256.];
    let all = j.visible();
    let search = |hits: &[(Rect, Action)]| {
        hits.iter()
            .find(|(_, a)| matches!(a, Action::Search))
            .unwrap()
            .0
    };
    let field = search(&draw(&mut j, screen));
    j.grid.scroll(0.5);
    let moved = draw(&mut j, screen);
    assert_eq!(search(&moved), field);
    assert_eq!(tiles(&mut j, screen), all[..18]);
    for (r, a) in moved {
        if matches!(a, Action::Select(_)) {
            assert!(r[1] >= 56. && r[1] + r[3] <= 245.);
        }
    }
    assert!(!j.grid.press([150., 41.]));
    assert!(j.grid.press([150., 67.]));
    let held = tiles(&mut j, screen);
    j.grid.scroll(3.);
    assert_eq!(tiles(&mut j, screen), held);
    j.grid.drag([185., 299.]);
    assert_eq!(tiles(&mut j, screen).last(), all.last());
    assert_eq!(search(&draw(&mut j, screen)), field);
    j.grid.cancel();
    j.grid.drag([150., 0.]);
    assert_eq!(tiles(&mut j, screen).last(), all.last());
    assert!(j.grid.press([150., 56.]));
    j.grid.cancel();
    assert_eq!(tiles(&mut j, screen), all[..15]);
    assert_eq!(j.selected, Some(all[0]));
}

#[test]
fn a_shorter_list_resets_to_the_top_and_needs_no_scrollbar() {
    let mut j = filled_journal();
    let screen = [384., 256.];
    let first = tiles(&mut j, screen);
    j.grid.key("end");
    assert_ne!(tiles(&mut j, screen), first);
    j.apply(Action::ClearSearch, false);
    assert_eq!(tiles(&mut j, screen), first);
    j.grid.key("end");
    j.book
        .records
        .retain(|id, _| first.contains(&index(id).unwrap()));
    assert_eq!(tiles(&mut j, screen), first);
    assert!(!j.grid.press([150., 65.]));
    j.grid.scroll(5.);
    assert_eq!(tiles(&mut j, screen), first);
}

#[test]
fn lookup_and_back_reveal_the_record_even_after_grid_resize() {
    let mut j = filled_journal();
    let screen = [384., 256.];
    let all = j.visible();
    let first = tiles(&mut j, screen);
    let last = *all.last().unwrap();
    j.apply(Action::Select(last), false);
    assert!(tiles(&mut j, screen).contains(&last));
    j.grid.key("home");
    j.grid.scroll(f32::NAN);
    j.grid.scroll(f32::INFINITY);
    j.apply(Action::Mode(!j.uses), false);
    assert_eq!(tiles(&mut j, screen), first);
    assert_eq!(j.selected, Some(last));
    j.apply(Action::Select(first[0]), false);
    let wide = [640., 360.];
    assert!(tiles(&mut j, wide).len() > first.len());
    j.apply(Action::Back, false);
    assert_eq!(j.selected, Some(last));
    assert!(tiles(&mut j, wide).contains(&last));
    assert!(tiles(&mut j, [320., 240.]).contains(&last));
}
