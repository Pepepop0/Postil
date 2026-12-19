//! Editing commands of the view: clipboard, undo, formatting, Enter and Tab.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{ClipboardEntry, ClipboardItem, Context, Image};
use postil_host::Asset;

use super::buffer::TextBuffer;
use super::edit::Edit;
use super::format::{self, LineFormat};
use super::lines;
use super::table_nav::{self, Step};
use super::view::{EditorEvent, EditorMode, TextEditor};
use crate::render::images::extension;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Bold,
    Italic,
    Strike,
    Code,
    Link,
    Bullet,
    Checkbox,
    Quote,
    Heading,
    /// Sets the heading level of the lines (1 to 3), or removes it when already that level.
    SetHeading(usize),
    Table,
}

/// Distinguishes images pasted within the same millisecond.
static PASTED: AtomicU64 = AtomicU64::new(0);

impl TextEditor {
    /// Applies a toolbar or shortcut format to the selection.
    pub fn apply_format(&mut self, format: Format, cx: &mut Context<Self>) {
        let (text, sel) = (self.buffer.text(), self.buffer.selection());
        let edit = match format {
            Format::Bold => format::wrap(text, sel, "**"),
            Format::Italic => format::wrap(text, sel, "*"),
            Format::Strike => format::wrap(text, sel, "~~"),
            Format::Code => format::wrap(text, sel, "`"),
            Format::Link => format::link(text, sel),
            Format::Bullet => format::toggle_lines(text, sel, LineFormat::Bullet),
            Format::Checkbox => format::toggle_lines(text, sel, LineFormat::Checkbox),
            Format::Quote => format::toggle_lines(text, sel, LineFormat::Quote),
            Format::Heading => lines::cycle_heading(text, sel),
            Format::SetHeading(level) => lines::set_heading(text, sel, level),
            Format::Table => table_nav::insert_template(text, self.buffer.cursor()),
        };
        self.apply(edit, cx);
    }

    pub(super) fn apply(&mut self, edit: Edit, cx: &mut Context<Self>) {
        self.edit(cx, |buffer| buffer.apply(edit));
    }

    pub(super) fn copy(&mut self, cx: &mut Context<Self>) {
        if self.buffer.has_selection() {
            let selected = self.buffer.selected_text().to_string();
            cx.write_to_clipboard(ClipboardItem::new_string(selected));
        }
    }

    pub(super) fn cut(&mut self, cx: &mut Context<Self>) {
        let mut cut = None;
        self.edit(cx, |buffer| {
            cut = buffer.cut();
            cut.is_some()
        });
        if let Some(text) = cut {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(super) fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        if let Some(text) = item.text().filter(|text| !text.is_empty()) {
            let text = text.replace("\r\n", "\n").replace('\r', "\n");
            let text = match self.mode {
                EditorMode::MultiLine => text,
                EditorMode::SingleLine => text.replace('\n', " "),
            };
            self.edit(cx, |buffer| buffer.replace_selection(&text));
            return;
        }
        self.paste_clipboard_image(cx);
    }

    /// Pastes the image on the clipboard, if there is one and this is a document.
    pub(super) fn paste_clipboard_image(&mut self, cx: &mut Context<Self>) {
        let Some(item) = cx.read_from_clipboard() else {
            return;
        };
        let image = item.entries().iter().find_map(|entry| match entry {
            ClipboardEntry::Image(image) => Some(image),
            _ => None,
        });
        if let Some(image) = image.filter(|_| self.is_document()) {
            self.paste_image(image, cx);
        }
    }

    /// Inserts `![](anexos/img-<ms>-<n>.<ext>)` and hands the bytes to the owner untouched.
    fn paste_image(&mut self, image: &Image, cx: &mut Context<Self>) {
        let Some(store) = self.images.clone() else {
            return;
        };
        let millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_millis());
        let counter = PASTED.fetch_add(1, Ordering::Relaxed);
        let path = format!("anexos/img-{millis}-{counter}.{}", extension(image.format));
        store.remember(&path, image.clone());
        let reference = format!("![]({path})");
        self.edit(cx, |buffer| buffer.replace_selection(&reference));
        let data = image.bytes.clone();
        cx.emit(EditorEvent::AssetPasted(Asset { path, data }));
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, TextBuffer::undo);
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, TextBuffer::redo);
    }

    /// Ctrl+E: reports the toggle action; `false` when the document has none.
    pub(super) fn toggle(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(action) = self.toggle_action.clone() else {
            return false;
        };
        cx.emit(EditorEvent::Action(action));
        true
    }

    pub(super) fn toggle_checkbox(&mut self, cx: &mut Context<Self>) {
        let edit = format::toggle_checkbox(self.buffer.text(), self.buffer.cursor());
        self.apply(edit, cx);
    }

    /// Enter in a document: table rows, lists, quotes and indentation continue.
    pub(super) fn enter(&mut self, cx: &mut Context<Self>) {
        let (text, caret) = (self.buffer.text(), self.buffer.cursor());
        let smart = (!self.buffer.has_selection() && self.is_document())
            .then(|| table_nav::enter(text, caret).or_else(|| format::enter(text, caret)))
            .flatten();
        match smart {
            Some(edit) => self.apply(edit, cx),
            None => self.edit(cx, |buffer| buffer.insert("\n")),
        }
    }

    /// Tab: next table cell, Shift+Tab previous; in lists and quotes it indents or outdents the
    /// lines touched; elsewhere Tab inserts two spaces.
    pub(super) fn tab(&mut self, step: Step, cx: &mut Context<Self>) {
        let (text, caret) = (self.buffer.text(), self.buffer.cursor());
        let structural = table_nav::tab(text, caret, step)
            .or_else(|| lines::shift_indent(text, self.buffer.selection(), step));
        match structural {
            Some(edit) => self.apply(edit, cx),
            None if step == Step::Next => self.edit(cx, |buffer| buffer.insert("  ")),
            None => {}
        }
    }
}
