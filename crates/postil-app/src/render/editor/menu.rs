//! The right-click menu of a document: the image under the pointer (Open, Copy, Delete) and
//! pasting an image from the clipboard.

use std::ops::Range;
use std::rc::Rc;

use gpui::{AnyElement, App, ClipboardEntry, Context, MouseDownEvent, Pixels, Point, Window};

use super::edit::Edit;
use super::inline::whole_image;
use super::motion::{line_end, line_start};
use super::view::TextEditor;
use crate::render::images::{Action, MenuEntry, popup, viewer_entries};

pub(super) struct EditorMenu {
    position: Point<Pixels>,
    /// The image line under the pointer.
    image: Option<ImageLine>,
    paste: bool,
}

struct ImageLine {
    path: String,
    /// The line without its line break.
    line: Range<usize>,
}

impl TextEditor {
    pub(super) fn on_context_menu(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        let menu = self.menu_at(event.position, cx);
        self.menu = menu.filter(|menu| menu.image.is_some() || menu.paste);
        cx.notify();
    }

    fn menu_at(&self, position: Point<Pixels>, cx: &App) -> Option<EditorMenu> {
        self.images.as_ref().filter(|_| self.is_document())?;
        let image = self.image_under(position);
        let paste = clipboard_has_image(cx);
        Some(EditorMenu {
            position,
            image,
            paste,
        })
    }

    fn image_under(&self, position: Point<Pixels>) -> Option<ImageLine> {
        let line = self.shared.line_under(position)?;
        let (_, path) = whole_image(self.buffer.text()[line.clone()].trim())?;
        Some(ImageLine {
            path: path.to_string(),
            line,
        })
    }

    pub(super) fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    pub(super) fn render_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let store = self.images.as_ref()?;
        let weak = cx.weak_entity();
        let mut entries = Vec::new();
        if let Some(image) = &menu.image {
            entries.extend(viewer_entries(store, &image.path));
            let (line, path) = (image.line.clone(), image.path.clone());
            let target = weak.clone();
            let delete: Action = Rc::new(move |_, cx| {
                // An Err means the editor is gone: nothing to delete from.
                let _ = target.update(cx, |editor, cx| {
                    editor.delete_image_line(line.clone(), &path, cx)
                });
            });
            entries.push(MenuEntry::new("Excluir imagem", delete));
        }
        if menu.paste {
            let target = weak.clone();
            let paste: Action = Rc::new(move |_, cx| {
                let _ = target.update(cx, |editor, cx| editor.paste_clipboard_image(cx));
            });
            entries.push(MenuEntry::new("Colar imagem", paste));
        }
        let close: Action = Rc::new(move |_, cx| {
            let _ = weak.update(cx, |editor, cx| editor.close_menu(cx));
        });
        let id = format!("editor-menu-{}", cx.entity_id());
        Some(popup(id.into(), menu.position, entries, close))
    }

    /// Removes the image line and one of its line breaks; the text stays one undo step away.
    /// Does nothing when `line` no longer holds that image (the text changed under the menu).
    fn delete_image_line(&mut self, line: Range<usize>, path: &str, cx: &mut Context<Self>) {
        let text = self.buffer.text();
        let image = text
            .get(line.clone())
            .and_then(|line| whole_image(line.trim()));
        if image.is_none_or(|(_, found)| found != path) {
            return;
        }
        let (start, end) = (line_start(text, line.start), line_end(text, line.start));
        let range = if text[end..].starts_with('\n') {
            start..end + 1
        } else {
            start.saturating_sub(1)..end
        };
        let caret = range.start;
        self.apply(Edit::caret_at(range, String::new(), caret), cx);
    }
}

fn clipboard_has_image(cx: &App) -> bool {
    cx.read_from_clipboard().is_some_and(|item| {
        let entries = item.entries();
        entries
            .iter()
            .any(|entry| matches!(entry, ClipboardEntry::Image(_)))
    })
}
