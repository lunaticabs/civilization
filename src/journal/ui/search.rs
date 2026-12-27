use super::*;
use mod_api::{
    TextEdit,
    client::widgets::{Outcome, TextField, WidgetId, Widgets},
};

pub(super) struct Search {
    fields: Widgets,
    id: WidgetId,
    preview: Option<TextEdit>,
}
impl Default for Search {
    fn default() -> Self {
        let mut fields = Widgets::new();
        let id = fields.add_text_field(TextField::new([0.; 4], 32));
        Self {
            fields,
            id,
            preview: None,
        }
    }
}

// The IME caret indexes UTF-8 bytes. The SDK's EditBox uses character indices.
// Preview on a copy so cancellation also restores the original selection.
fn compose(edit: &TextEdit, text: &str, byte: usize) -> TextEdit {
    let mut shown = edit.clone();
    let start = shown.selected().0;
    shown.max_length += text.encode_utf16().count();
    shown.insert_text(text);
    let caret = text[..text.floor_char_boundary(byte.min(text.len()))]
        .chars()
        .count();
    shown.set_cursor((start + caret).min(shown.cursor), false);
    shown.highlight = start;
    shown
}
impl Search {
    pub(super) fn value(&self) -> &str {
        self.fields.text_field(self.id).unwrap().value()
    }
    pub(super) fn clear(&mut self) {
        self.fields.text_field_mut(self.id).unwrap().set_value("");
        self.preview = None;
    }
    pub(super) fn blur(&mut self) {
        self.preview = None;
        self.fields.mouse_released(0);
    }
    pub(super) fn draw(&mut self, h: &dyn ClientHost, p: &mut Page, rect: Rect, typing: bool) {
        let field = self.fields.text_field_mut(self.id).unwrap();
        field.rect = rect;
        if !typing {
            let placeholder = tr(h, "search");
            p.button(
                rect,
                if field.value().is_empty() {
                    &placeholder
                } else {
                    field.value()
                },
                Action::Search,
                false,
            );
            self.fields.set_focus(h, None);
            return;
        }
        p.hits.push((rect, Action::Search));
        let original = self
            .preview
            .as_ref()
            .map(|edit| std::mem::replace(&mut field.edit, edit.clone()));
        self.fields.set_focus(h, Some(self.id));
        let _ = self.fields.draw(p.d, h, p.mouse);
        if let Some(edit) = original {
            self.fields.text_field_mut(self.id).unwrap().edit = edit;
        }
    }
    pub(super) fn focus(
        &mut self,
        h: &dyn ClientHost,
        mouse: [f32; 2],
        button: i32,
        modifiers: u32,
    ) {
        if self.fields.focused().is_some() {
            self.fields.mouse_pressed(h, mouse, button, modifiers);
        }
        self.fields.set_focus(h, Some(self.id));
    }
}
pub(crate) fn preedit(screen: &ScreenView, text: &str, byte: usize) -> bool {
    active(screen)
        && with(|s| {
            if !s.open || !s.typing {
                return false;
            }
            let q = &mut s.search;
            q.preview = (!text.is_empty())
                .then(|| compose(&q.fields.text_field(q.id).unwrap().edit, text, byte));
            true
        })
}
pub(crate) fn typed(h: &dyn ClientHost, c: char) -> bool {
    with(|s| {
        if s.open && s.typing {
            s.search.preview = None;
            if matches!(s.search.fields.char_typed(h, c), Outcome::Changed(_)) {
                s.filter()
            }
        }
        s.open
    })
}
impl Journal {
    pub(super) fn edit_key(&mut self, h: &dyn ClientHost, key: &str, modifiers: u32) {
        if self.search.preview.is_some() {
            if key == "escape" {
                self.search.preview = None;
            }
            return;
        }
        if matches!(key, "escape" | "enter" | "keypad.enter") {
            self.blur();
        } else if key != "tab"
            && matches!(
                self.search
                    .fields
                    .key_pressed(h, &format!("key.keyboard.{key}"), modifiers),
                Outcome::Changed(_)
            )
        {
            self.filter()
        }
    }
    pub(super) fn blur(&mut self) {
        self.typing = false;
        self.search.blur();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preedit_does_not_filter_and_fire_bow_search_survives_playback() {
        let mut j = Journal::default();
        j.names = entries().iter().map(|e| e.name.to_owned()).collect();
        let loc: mod_api::serde_json::Value = mod_api::serde_json::from_slice(
            &std::fs::read("assets/civilization/lang/zh_cn.json").unwrap(),
        )
        .unwrap();
        j.aliases = entries()
            .iter()
            .map(|e| {
                loc[format!("journal.civilization.pinyin.{}", e.name)]
                    .as_str()
                    .unwrap()
                    .into()
            })
            .collect();
        j.show();
        j.debug = true;
        j.apply(Action::Tab(Tab::All), false);
        j.apply(Action::Search, false);
        j.search.preview = Some(compose(&TextEdit::new(32), "huo", 3));
        assert_eq!(j.visible().len(), entries().len());
        j.search
            .fields
            .text_field_mut(j.search.id)
            .unwrap()
            .set_value("Huo Tang");
        j.filter();
        let fire = index("civilization:hearth").unwrap();
        assert_eq!(j.visible(), [fire]);
        j.apply(Action::Mode(true), false);
        j.apply(Action::Demo(j.lessons()[0]), false);
        assert!(j.search.preview.is_none() && !j.typing);
        j.demo_key("escape");
        assert_eq!(j.selected, Some(fire));
        assert_eq!(j.search.value(), "Huo Tang");
        assert!(j.book.records.is_empty());
    }
    #[test]
    fn preedit_replaces_selection_only_in_preview() {
        let mut edit = TextEdit::new(4);
        edit.set_value("燧火片");
        edit.set_cursor(1, false);
        edit.set_cursor(2, true);
        let preview = compose(&edit, "石shi", 4);
        assert_eq!((&preview.value[..], preview.cursor), ("燧石shi片", 3));
        assert_eq!(compose(&edit, "石", 1).cursor, 1);
        assert_eq!(edit.value, "燧火片");
        edit.insert_text("石");
        assert_eq!(edit.value, "燧石片");
    }
}
