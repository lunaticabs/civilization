use super::{
    Book,
    catalog::*,
    knowledge::{Guide, HEARTH, Skill},
};
use mod_api::{ClientHost, DrawContext, Identifier, ItemKey, ItemStack, ScreenView};
use std::sync::Mutex;

mod demo;
mod field;
#[cfg(test)]
mod progression_tests;
mod transfer;
mod tree;
pub(crate) use demo::{drag, release, submit_preview};
pub(crate) use transfer::frame;
mod search;
pub(crate) use search::{preedit, typed};
const ROWS: usize = 7;
type Rect = [f32; 4];
#[derive(Clone, Copy)]
enum Action {
    Demo(demo::Lesson),
    Fill(mod_api::MenuRef),
    Control(demo::Control),
    Open,
    Close,
    Tab(Tab),
    Guide(usize),
    Answer,
    Node(Skill),
    Chapter(usize),
    Search,
    Select(usize),
    Mode(bool),
    Turn(isize),
    List(isize),
    Back,
    Link(usize, usize, usize),
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Tab {
    #[default]
    Mine,
    Clues,
    Tree,
    All,
}
#[derive(Clone, Copy, Default)]
struct Location {
    tab: Tab,
    guide: usize,
    expanded: bool,
    text_page: usize,
    node: Option<Skill>,
    route: usize,
}
#[derive(Default)]
struct Journal {
    book: Book,
    synced: bool,
    guides: Vec<Guide>,
    recent: std::collections::BTreeSet<usize>,
    nav: Location,
    text_pages: usize,
    debug: bool,
    open: bool,
    player: Option<demo::Player>,
    pending: Option<transfer::Request>,
    error: Option<&'static str>,
    chapter: Option<usize>,
    search: search::Search,
    typing: bool,
    selected: Option<usize>,
    page: usize,
    uses: bool,
    method: usize,
    alternatives: [usize; 4],
    history: Vec<(Location, Option<usize>, bool, usize)>,
    hits: Vec<(Rect, Action)>,
    language: Option<String>,
    names: Vec<String>,
    aliases: Vec<String>,
    icons: Vec<Option<ItemKey>>,
}
static STATE: Mutex<Option<Journal>> = Mutex::new(None);
fn with<T>(f: impl FnOnce(&mut Journal) -> T) -> T {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(state.get_or_insert_with(Journal::default))
}
pub(crate) fn debug_enabled() -> bool {
    static DEBUG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DEBUG.get_or_init(|| std::env::var("CIVILIZATION_JOURNAL_DEBUG").as_deref() == Ok("1"))
}

// Tooltip callbacks may run during drawing. Never recursively lock the journal.
pub(crate) fn tooltip_known(id: &str) -> bool {
    STATE
        .try_lock()
        .is_ok_and(|s| s.as_ref().is_some_and(|j| j.book.has(id)))
}

pub(super) fn sync(book: Book, first: bool) -> Vec<Skill> {
    with(|s| s.sync(book, first))
}
impl Journal {
    fn sync(&mut self, book: Book, first: bool) -> Vec<Skill> {
        let old = self.guides.get(self.nav.guide).copied();
        // Suppress a wall of "new" marks on login. Afterwards only changes
        // since this session's previous snapshot get a margin mark.
        if self.synced {
            for (i, e) in entries().iter().enumerate() {
                if book.records.get(&e.id) > self.book.records.get(&e.id) {
                    self.recent.insert(i);
                }
            }
        }
        let guides = book.guides();
        // Opening the journal can build guides before the login snapshot arrives.
        // A first-find event is a live change even if it arrived before login.
        let discoveries = if self.synced || first {
            self.discoveries(&guides)
        } else {
            Vec::new()
        };
        self.synced = true;
        self.guides = guides;
        self.book = book;
        self.hits.clear();
        self.history.clear();
        if let Some(i) = self.guides.iter().position(|g| Some(*g) == old) {
            self.nav.guide = i;
        } else {
            self.nav.expanded = false;
            self.nav.guide = self.guides.iter().position(|g| !g.done).unwrap_or(0);
            self.nav.text_page = 0;
        }
        if self.nav.tab == Tab::Tree && !self.guides.iter().any(|g| g.skill == self.nav.node) {
            self.nav.node = self.first_node();
        }
        if self.open && self.selected.is_none_or(|i| !self.visible_item(i)) {
            self.filter();
        } else if self.open {
            self.match_input();
        }
        discoveries
    }
}
pub(crate) fn reset() {
    with(|s| *s = Journal::default())
}
pub(crate) fn close() {
    with(|s| {
        s.open = false;
        s.pending = None;
        s.player = None;
        s.blur();
        s.hits.clear()
    })
}
pub(crate) fn open() -> bool {
    with(|s| s.open)
}
fn active(screen: &ScreenView) -> bool {
    matches!(screen.id, "inventory" | "creative")
}
fn inside([x, y, w, h]: Rect, [px, py]: [f32; 2]) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}
fn tr(h: &dyn ClientHost, key: &str) -> String {
    h.translate(&format!("journal.civilization.{key}"))
        .unwrap_or_else(|| key.to_owned())
}
fn icon(h: &dyn ClientHost, id: &str) -> Option<ItemKey> {
    h.item_key(&Identifier::parse(id).ok()?)
}

impl Journal {
    #[cfg(test)]
    fn test_catalog() -> Self {
        let mut j = Self {
            debug: true,
            ..Self::default()
        };
        j.apply(Action::Tab(Tab::All), false);
        j.select(None, false);
        j
    }
    fn rank(&self, i: usize) -> &'static str {
        let id = &entries()[i].id;
        match self.book.records.get(id) {
            Some(2) => "master",
            Some(_) => "seen",
            _ => "unknown",
        }
    }
    fn visible(&self) -> Vec<usize> {
        let query = self.search.value().to_lowercase();
        let pinyin = query.replace([' ', '\''], "");
        entries()
            .iter()
            .enumerate()
            .filter(|(i, e)| {
                self.chapter.is_none_or(|c| e.chapter == c)
                    && self.visible_item(*i)
                    && (query.is_empty()
                        || e.name.contains(&query)
                        || self.names[*i].to_lowercase().contains(&query)
                        || (!pinyin.is_empty() && self.aliases[*i].contains(&pinyin)))
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn choices(&self) -> Vec<&'static Method> {
        let Some(i) = self.selected else {
            return vec![];
        };
        methods()
            .iter()
            .filter(|m| m.related(&entries()[i].id, self.uses) && self.visible_method(m))
            .collect()
    }
    fn select(&mut self, idx: Option<usize>, uses: bool) {
        self.selected = idx.filter(|&i| self.visible_item(i));
        if self.nav.tab == Tab::Mine
            && let Some(i) = self.selected
        {
            self.recent.remove(&i);
        }
        self.method = 0;
        self.uses = uses;
        if self.choices().is_empty() {
            self.uses = !uses
        }
        self.match_input();
    }
    // When looking up a use, show that particular member of an interchangeable group.
    fn match_input(&mut self) {
        self.pending = None;
        self.error = None;
        self.alternatives = [0; 4];
        if let Some(i) = self.selected
            && let Some(m) = self.choices().get(self.method)
        {
            for (slot, g) in m.inputs.iter().enumerate() {
                self.alternatives[slot] = g
                    .ids
                    .iter()
                    .position(|id| self.uses && *id == entries()[i].id)
                    .unwrap_or_else(|| self.preferred(g));
            }
        }
    }
    fn jump(&mut self, i: usize) {
        if !self.visible_item(i) {
            return;
        }
        if self.selected != Some(i) || self.in_field() {
            self.remember();
        }
        if self.in_field() {
            self.nav = Location::default();
        }
        self.select(Some(i), false)
    }
    fn filter(&mut self) {
        self.page = 0;
        self.history.clear();
        self.select(self.visible().first().copied(), false);
    }
    fn show(&mut self) {
        self.open = true;
        self.nav = Location::default();
        self.debug = debug_enabled();
        self.guides = self.book.guides();
        self.chapter = None;
        self.search.clear();
        self.blur();
        self.filter();
    }
    fn turn(&mut self, step: isize) {
        if self.in_field() {
            self.turn_field(step);
            return;
        }
        let n = self.choices().len();
        if n > 0 {
            self.method = (self.method as isize + step).rem_euclid(n as isize) as usize;
            self.match_input()
        }
    }
    fn apply(&mut self, a: Action, right: bool) {
        self.blur();
        self.error = None;
        self.pending = None;
        match a {
            Action::Fill(menu) => {
                let method = if self.nav.tab == Tab::Clues && self.nav.expanded {
                    self.guides.get(self.nav.guide).and_then(|g| g.recipe())
                } else {
                    self.choices().get(self.method).copied()
                };
                if !right && let Some(m) = method.filter(|m| m.crafting()) {
                    let alternatives = if self.nav.tab == Tab::Clues {
                        std::array::from_fn(|i| {
                            m.inputs.get(i).map_or(0, |slot| self.preferred(slot))
                        })
                    } else {
                        self.alternatives
                    };
                    self.pending = Some(transfer::Request {
                        menu,
                        method: m,
                        alternatives,
                    });
                }
            }
            Action::Demo(lesson) => self.play(lesson),
            Action::Control(c) => self.control(c),
            Action::Open => self.show(),
            Action::Close => self.open = false,
            Action::Tab(tab) => {
                if tab == Tab::All && !self.debug {
                    return;
                }
                self.nav = Location {
                    tab,
                    ..Location::default()
                };
                self.chapter = None;
                self.search.clear();
                self.filter();
                self.nav.guide = self.guides.iter().position(|g| !g.done).unwrap_or(0);
                if tab == Tab::Tree {
                    self.nav.node = self.first_node();
                }
            }
            Action::Guide(i) => self.read_guide(i),
            Action::Answer => {
                self.nav.expanded = !self.nav.expanded;
                self.nav.text_page = 0;
            }
            Action::Node(node) => {
                self.nav.node = Some(node);
                self.nav.route = 0;
            }
            Action::Chapter(c) => {
                self.chapter = (self.chapter != Some(c)).then_some(c);
                self.search.clear();
                self.filter()
            }
            Action::Search => {
                self.typing = true;
                if right {
                    self.search.clear();
                    self.filter()
                }
            }
            Action::Select(i) => self.jump(i),
            Action::Mode(uses) => self.select(self.selected, uses),
            Action::Turn(d) => self.turn(d),
            Action::List(d) if self.in_field() => self.step_field(d),
            Action::List(d) => {
                let items = self.visible();
                let count = items.len().div_ceil(ROWS).max(1);
                self.page = (self.page as isize + d).rem_euclid(count as isize) as usize;
                self.select(items.get(self.page * ROWS).copied(), false)
            }
            Action::Back => {
                if let Some((nav, i, uses, n)) = self.history.pop() {
                    self.nav = nav;
                    self.select(i, uses);
                    self.method = n;
                    self.match_input()
                }
            }
            Action::Link(i, slot, count) => {
                if right && count > 1 {
                    if let Some(m) = self.choices().get(self.method) {
                        let group = &m.inputs[slot];
                        let curr = self.alternatives[slot];
                        if let Some(next) = (1..=group.ids.len())
                            .map(|n| (curr + n) % group.ids.len())
                            .find(|&n| self.can_link(&group.ids[n]))
                        {
                            self.alternatives[slot] = next;
                        }
                    }
                } else {
                    self.jump(i)
                }
            }
        }
        self.hits.clear();
    }
    fn prepare(&mut self, h: &dyn ClientHost) {
        // The player can switch languages without leaving the world.
        let language = h.client_session().client_language();
        if self.language != language {
            self.language = language;
            self.names.clear();
            self.aliases.clear();
            self.icons.clear();
        }
        if self.names.is_empty() {
            for e in entries() {
                let key = icon(h, &e.id);
                self.names.push(
                    key.map(|key| h.hover_name(&ItemStack::of(key)))
                        .unwrap_or_else(|| e.name.into()),
                );
                self.aliases.push(
                    h.translate(&format!("journal.civilization.pinyin.{}", e.name))
                        .unwrap_or_default(),
                );
                self.icons.push(key);
            }
        }
    }
}
pub(crate) fn key(
    h: &dyn ClientHost,
    screen: &ScreenView,
    key: &str,
    repeat: bool,
    modifiers: u32,
) -> bool {
    if !active(screen) {
        return false;
    }
    let key = key.strip_prefix("key.keyboard.").unwrap_or(key);
    with(|s| {
        if !s.open {
            if repeat || !matches!(key, "j" | "r" | "u") {
                return false;
            }
            let hover = h
                .screen_hovered_item()
                .and_then(|item| index(&item.id(h)))
                .filter(|&i| s.book.has(&entries()[i].id));
            if hover.is_none() && (key != "j" || screen.id == "creative") {
                return false;
            }
            s.prepare(h);
            s.show();
            if let Some(i) = hover {
                s.select(Some(i), key == "u");
                s.page = s.visible().iter().position(|v| *v == i).unwrap_or(0) / ROWS
            }
            return true;
        }
        if s.player.is_some() {
            if !repeat {
                s.demo_key(key);
            }
            return true;
        }
        if s.typing {
            s.edit_key(h, key, modifiers);
            return true;
        }
        if !repeat {
            match key {
                "j" | "escape" | "e" => s.apply(Action::Close, false),
                "right" => s.turn(1),
                "left" => s.turn(-1),
                "up" => s.apply(Action::List(-1), false),
                "down" => s.apply(Action::List(1), false),
                "backspace" => s.apply(Action::Back, false),
                "r" | "u" if !s.in_field() => s.select(s.selected, key == "u"),
                _ => {}
            }
        }
        true
    })
}
pub(crate) fn click(h: &dyn ClientHost, screen: &ScreenView, button: i32, modifiers: u32) -> bool {
    if !active(screen) {
        return false;
    }
    with(|s| {
        let was = s.open;
        if let Some(&(_, a)) = s
            .hits
            .iter()
            .rev()
            .find(|(rect, _)| inside(*rect, screen.mouse))
        {
            if matches!(button, 0 | 1) {
                s.apply(a, button == 1);
                if s.typing {
                    s.search.focus(h, screen.mouse, button, modifiers);
                }
            }
        } else {
            s.blur()
        }
        was || s.open
    })
}
pub(crate) fn scroll(screen: &ScreenView, amount: f64) -> bool {
    if !active(screen) {
        return false;
    }
    with(|s| {
        if s.open && s.player.is_none() && amount != 0. {
            let step = if amount > 0. { -1 } else { 1 };
            if s.hits.iter().any(|(r, a)| {
                matches!(a, Action::Select(_) | Action::List(_) | Action::Guide(_))
                    && inside(*r, screen.mouse)
            }) {
                s.apply(Action::List(step), false)
            } else {
                s.turn(step)
            }
        }
        s.open
    })
}

const INK: u32 = 0xff38281d;
const MUTED: u32 = 0xff75593a;
const PAPER: u32 = 0xffffedc5;
const DARK: u32 = 0xff443024;
const GREEN: u32 = 0xff26594c;
const RUST: u32 = 0xff923f24;
const LIGHT: u32 = 0xfffff1cd;
struct Page<'a> {
    d: &'a mut dyn DrawContext,
    mouse: [f32; 2],
    hits: Vec<(Rect, Action)>,
}
impl Page<'_> {
    fn text(&mut self, x: f32, y: f32, s: &str, c: u32) {
        self.d.text(s, [x, y], c, false)
    }
    fn fit(&self, s: &str, w: f32) -> String {
        if self.d.text_width(s) <= w {
            return s.into();
        }
        let mut line = String::new();
        for ch in s.chars() {
            if self.d.text_width(&format!("{line}{ch}..")) > w {
                break;
            }
            line.push(ch);
        }
        line + ".."
    }
    fn middle(&mut self, [x, y, w, h]: Rect, s: &str, color: u32) {
        let label = self.fit(s, w - 3.);
        self.text(
            x + ((w - self.d.text_width(&label)) / 2.).floor(),
            y + ((h - 8.) / 2.).floor(),
            &label,
            color,
        )
    }
    fn wrap(&self, s: &str, w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for ch in s.chars() {
            line.push(ch);
            if self.d.text_width(&line) > w {
                let split = line.len() - ch.len_utf8();
                let at = line.rfind(' ').filter(|i| *i > 0).unwrap_or_else(|| {
                    if "，。！？、".contains(ch) {
                        line[..split]
                            .char_indices()
                            .next_back()
                            .map(|(i, _)| i)
                            .unwrap_or(split)
                    } else {
                        split
                    }
                });
                let rest = line.split_off(at);
                lines.push(line.trim().to_owned());
                line = rest.trim_start().to_owned();
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }
    fn paragraph(&mut self, [x, y, w, h]: Rect, s: &str) {
        for (row, line) in self.wrap(s, w).iter().take((h / 10.) as usize).enumerate() {
            self.text(x, y + row as f32 * 10., line, INK);
        }
    }
    fn button(&mut self, r: Rect, label: &str, a: Action, selected: bool) {
        let over = inside(r, self.mouse);
        self.d.fill(
            r,
            if over {
                RUST
            } else if selected {
                GREEN
            } else {
                0xffe6cc98
            },
        );
        self.middle(r, label, if selected || over { LIGHT } else { INK });
        self.hits.push((r, a))
    }
    fn arrows(&mut self, x: f32, y: f32, w: f32, i: usize, n: usize, list: bool) {
        if n < 2 {
            return;
        }
        let action = |step| {
            if list {
                Action::List(step)
            } else {
                Action::Turn(step)
            }
        };
        self.button([x, y, 15., 13.], "<", action(-1), false);
        self.button([x + w - 15., y, 15., 13.], ">", action(1), false);
        self.middle([x + 15., y, w - 30., 13.], &format!("{}/{n}", i + 1), INK);
    }
}
pub(crate) fn draw(h: &dyn ClientHost, screen: &ScreenView, d: &mut dyn DrawContext) {
    if !active(screen) {
        return;
    }
    let [width, height] = d.size();
    let mut page = Page {
        d,
        mouse: screen.mouse,
        hits: vec![],
    };
    with(|s| {
        if !s.open {
            let label = format!("{}  J", tr(h, "title"));
            let w = (page.d.text_width(&label) + 12.).max(74.);
            let r = [6., height - 24., w, 18.];
            page.d.fill([5., height - 25., w + 2., 20.], DARK);
            page.button(r, &label, Action::Open, true);
        } else {
            s.prepare(h);
            let w = (width - 12.).min(380.);
            let x = ((width - w) / 2.).floor();
            let y = ((height - 224.) / 2.).floor();
            page.d.fill([0., 0., width, height], 0xcf100f10);
            s.draw(h, &mut page, x, y, w, screen.id == "inventory");
        }
        s.hits = page.hits;
    });
}
impl Journal {
    fn ingredient(
        &self,
        p: &mut Page,
        tip: &mut Option<String>,
        [x, y]: [f32; 2],
        g: &Slot,
        slot: Option<usize>,
        count: u32,
    ) {
        let idx = slot.map_or(0, |s| self.alternatives[s] % g.ids.len());
        let Some(k) = index(&g.ids[idx]) else { return };
        let r = [x, y, 22., 22.];
        let hot = inside(r, p.mouse);
        if hot {
            *tip = Some(self.names[k].clone());
        }
        p.d.fill(r, if hot { 0xffd2ac70 } else { 0xffebd5a5 });
        if let Some(key) = self.icons[k] {
            p.d.item(key, [x + 2., y + 2.], 17.);
        }
        if count > 1 {
            p.d.text(&count.to_string(), [x + 15., y + 13.], 0xffffffff, true);
        }
        let choices = g.ids.iter().filter(|id| self.can_link(id)).count();
        if choices > 1 {
            p.text(x + 16., y, "+", GREEN);
        }
        p.hits
            .push((r, Action::Link(k, slot.unwrap_or(0), choices)));
    }

    fn draw(&mut self, h: &dyn ClientHost, p: &mut Page, x: f32, y: f32, w: f32, inventory: bool) {
        let t = |key: &str| tr(h, key);
        let left = (w * 0.34).floor();
        let a = x + left + 10.;
        let right = w - left - 19.;
        p.d.fill([x - 3., y - 3., w + 6., 230.], 0xff231b15);
        p.d.fill([x, y, w, 224.], PAPER);
        p.d.fill([x, y, w, 23.], DARK);
        if let Some(player) = &mut self.player {
            player.draw(h, p, x, y, w);
            return;
        }
        p.d.fill([x + 8., y - 2., 5., 26.], 0xffbc5430);
        let tabs = [
            (Tab::Mine, "mine"),
            (Tab::Clues, "clues"),
            (Tab::Tree, "tree"),
            (Tab::All, "all"),
        ];
        let n = if self.debug { 4 } else { 3 };
        let tab_w = ((w - 114.) / n as f32).min(57.).floor();
        let start = x + w - 25. - n as f32 * tab_w;
        let title = p.fit(&t("title"), start - x - 23.);
        p.text(x + 19., y + 8., &title, LIGHT);
        let label = t("count").replace("%s", &self.book.count().to_string());
        if start - x > 28. + p.d.text_width(&title) + p.d.text_width(&label) {
            p.text(
                start - p.d.text_width(&label) - 6.,
                y + 8.,
                &label,
                0xffdbb87e,
            );
        }
        for (i, &(tab, key)) in tabs.iter().take(n).enumerate() {
            p.button(
                [start + i as f32 * tab_w, y + 4., tab_w - 2., 15.],
                &t(key),
                Action::Tab(tab),
                self.nav.tab == tab,
            );
        }
        p.button([x + w - 22., y + 4., 17., 15.], "X", Action::Close, false);
        match self.nav.tab {
            Tab::Tree => return self.draw_tree(h, p, x, y, w),
            Tab::Clues => return self.draw_clues(h, p, x, y, w, inventory),
            _ => {}
        }
        p.d.fill([x, y + 23., left, 201.], 0xfff2dcae);
        p.d.fill([x + left, y + 23., 2., 199.], 0xffbd9561);
        let chapters: Vec<_> = CHAPTERS
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                self.nav.tab == Tab::All
                    || entries()
                        .iter()
                        .any(|e| e.chapter == *i && self.book.has(&e.id))
            })
            .collect();
        if chapters.is_empty() {
            p.middle([x + 4., y + 27., w - 8., 15.], &t("opening"), MUTED);
        }
        let tab = ((w - 8.) / chapters.len().max(1) as f32).floor();
        for (n, (i, (key, _))) in chapters.into_iter().enumerate() {
            p.button(
                [x + 4. + n as f32 * tab, y + 27., tab - 1., 15.],
                &t(key),
                Action::Chapter(i),
                self.chapter == Some(i),
            )
        }
        self.search
            .draw(h, p, [x + 5., y + 46., left - 10., 17.], self.typing);
        let items = self.visible();
        let count = items.len().div_ceil(ROWS);
        let mut tip = None;
        for (r, &i) in items.iter().skip(ROWS * self.page).take(ROWS).enumerate() {
            let row = [x + 5., y + 66. + 19. * r as f32, left - 10., 18.];
            let hot = inside(row, p.mouse);
            let sel = Some(i) == self.selected;
            p.hits.push((row, Action::Select(i)));
            if hot || sel {
                p.d.fill(row, if hot { RUST } else { GREEN })
            }
            let rank = self.rank(i);
            let marker = match rank {
                "master" => 0xffd99529,
                "seen" => 0xff499175,
                _ => 0xffbda580,
            };
            p.d.fill([row[0], row[1] + 3., 2., 12.], marker);
            if let Some(k) = self.icons[i] {
                p.d.item(k, [x + 9., row[1] + 1.], 16.);
            }
            let fresh = self.nav.tab == Tab::Mine && self.recent.contains(&i);
            if fresh {
                p.text(
                    x + left - 15.,
                    row[1] + 6.,
                    "*",
                    if hot || sel { LIGHT } else { RUST },
                );
            }
            let name = p.fit(&self.names[i], left - if fresh { 45. } else { 35. });
            p.text(
                x + 28.,
                row[1] + 5.,
                &name,
                if sel || hot { LIGHT } else { INK },
            );
            if hot {
                tip = Some(self.names[i].clone())
            }
        }
        if items.is_empty() {
            p.middle(
                [x + 4., y + 86., left - 8., 16.],
                &t(if self.search.value().is_empty() {
                    "empty"
                } else {
                    "nothing"
                }),
                MUTED,
            )
        }
        p.arrows(x + 6., y + 203., left - 12., self.page, count, true);
        let Some(i) = self.selected else {
            let empty = self.search.value().is_empty() && self.chapter.is_none();
            p.text(
                a,
                y + 60.,
                &t(if empty { "intro" } else { "nothing" }),
                RUST,
            );
            p.paragraph(
                [a, y + 85., right, 72.],
                &t(if empty { "first" } else { "more" }),
            );
            if let Some(n) = self.guides.iter().position(|g| !g.done) {
                p.button(
                    [a, y + 171., 105., 18.],
                    &t("clues"),
                    Action::Guide(n),
                    true,
                );
            }
            return;
        };
        let entry = &entries()[i];
        if let Some(k) = self.icons[i] {
            p.d.item(k, [a, y + 47.], 23.);
        }
        let title = p.fit(
            &self.names[i],
            right - if self.history.is_empty() { 27. } else { 73. },
        );
        p.text(a + 27., y + 49., &title, INK);
        p.text(a + 27., y + 60., &t(self.rank(i)), GREEN);
        if !self.history.is_empty() {
            p.button(
                [a + right - 38., y + 49., 38., 15.],
                &t("back"),
                Action::Back,
                false,
            )
        }
        let links = self.lessons();
        p.paragraph(
            [a, y + 74., right, if links.is_empty() { 40. } else { 20. }],
            &t(&format!("note.{}", entry.name)),
        );
        let link_space = links.len() < 3;
        let span = (right / links.len().max(3) as f32).floor();
        for (n, lesson) in links.into_iter().enumerate() {
            let dx = a + span * n as f32;
            let r = [dx, y + 96., span, 16.];
            let color = if inside(r, p.mouse) { RUST } else { GREEN };
            let label = p.fit(&t(lesson.title()), span - 10.);
            p.text(dx, y + 100., ">", color);
            p.text(dx + 8., y + 100., &label, color);
            p.d.fill([dx + 8., y + 109., p.d.text_width(&label), 1.], color);
            p.hits.push((r, Action::Demo(lesson)));
            if inside(r, p.mouse) {
                tip = Some(t("demo"));
            }
        }
        let pages = self.choices();
        for (j, key) in ["origin", "uses"].iter().enumerate() {
            if methods()
                .iter()
                .any(|m| m.related(&entry.id, j == 1) && self.visible_method(m))
            {
                p.button(
                    [a + 44. * j as f32, y + 115., 42., 14.],
                    &t(key),
                    Action::Mode(j == 1),
                    self.uses == (j == 1),
                )
            }
        }
        p.arrows(
            a + right - 77.,
            y + 115.,
            77.,
            self.method,
            pages.len(),
            false,
        );
        if let Some(m) = pages.get(self.method) {
            let action = t(m.action).replace("%s", &m.amount.to_string());
            let description = t(&format!("do.{}", m.action));
            if m.crafting() {
                p.text(a, y + 135., &action, RUST);
                for (n, cell) in m.grid().into_iter().enumerate() {
                    let dx = a + (n % 2) as f32 * 24.;
                    let dy = y + 150. + (n / 2) as f32 * 24.;
                    if let Some((slot, count)) = cell {
                        self.ingredient(p, &mut tip, [dx, dy], &m.inputs[slot], Some(slot), count);
                    } else {
                        p.d.fill([dx, dy, 22., 22.], 0xfff3dfb3);
                    }
                }
                p.text(a + 50., y + 169., "->", RUST);
                let out = &m.outputs[0];
                self.ingredient(p, &mut tip, [a + 65., y + 162.], out, None, out.count);
                p.paragraph([a + 95., y + 150., right - 95., 50.], &description);
            } else {
                let mut cursor = a;
                for (out, slots) in [(false, &m.inputs), (true, &m.outputs)] {
                    if out {
                        p.text(cursor + 2., y + 141., "->", RUST);
                        cursor += 18.;
                    }
                    for (slot, g) in slots.iter().enumerate() {
                        self.ingredient(
                            p,
                            &mut tip,
                            [cursor, y + 132.],
                            g,
                            (!out).then_some(slot),
                            g.count,
                        );
                        cursor += 26.;
                    }
                }
                p.text(a, y + 157., &action, RUST);
                p.paragraph([a, y + 169., right, 40.], &description);
            }
            let mut width = right;
            if inventory
                && m.crafting()
                && let Some(menu) = h.screen_menu()
            {
                let r = [a + right - 19., y + 202., 19., 18.];
                p.button(r, "+", Action::Fill(menu), true);
                if inside(r, p.mouse) {
                    tip = Some(t("fill"));
                }
                width -= 23.;
            }
            let help = p.fit(&t(self.error.unwrap_or("help")), width);
            p.text(
                a,
                y + 211.,
                &help,
                if self.error.is_some() { RUST } else { MUTED },
            );
        }
        if pages.is_empty() {
            self.draw_related(h, p, [a, y + 118., right, 99.], &entry.id);
        } else if link_space
            && let Some(n) = self
                .guides
                .iter()
                .position(|g| !g.done && g.related(&entry.id))
            && self.nav.tab != Tab::All
        {
            p.button(
                [a + right - span, y + 95., span, 16.],
                &t("clues"),
                Action::Guide(n),
                false,
            );
        }
        if let Some(label) = tip {
            let w = p.d.text_width(&label) + 10.;
            let x = (p.mouse[0] + 8.).min(p.d.size()[0] - w);
            let y = (p.mouse[1] - 17.).max(0.);
            p.d.fill([x, y, w, 14.], DARK);
            p.text(x + 5., y + 3., &label, LIGHT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
