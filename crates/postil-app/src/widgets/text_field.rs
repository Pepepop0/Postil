//! A single-line text field: selection, clipboard, Home/End, IME, an optional mask for secrets.
//! Enter submits, Escape reverts to the text the field had when it was focused.

mod element;
mod input;
mod keys;
mod line;
mod view;

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, EventEmitter, FocusHandle, Focusable, MouseDownEvent,
    MouseMoveEvent, Pixels, Point, ShapedLine, SharedString, Window,
};

use self::line::Line;
use crate::theme;

pub use self::keys::CONTEXT as TEXT_FIELD_CONTEXT;
pub use self::keys::bind as bind_keys;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextFieldEvent {
    /// The text changed; carries the new text.
    Changed(String),
    /// Enter was pressed.
    Submitted(String),
    /// Escape was pressed; the text is back to what it was when the field got focus.
    Cancelled,
    /// The field lost focus; carries the text it had.
    Blurred(String),
}

pub struct TextField {
    line: Line,
    placeholder: SharedString,
    masked: bool,
    font: Option<SharedString>,
    height: f32,
    /// The text Escape goes back to: set on focus, on submit and on `set_text`.
    restore: String,
    focus: FocusHandle,
    shaped: Option<ShapedLine>,
    bounds: Option<Bounds<Pixels>>,
    scroll: Pixels,
    selecting: bool,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextField {
    pub fn new(text: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        cx.on_focus(&focus, window, |field, _, _| {
            field.restore = field.line.text().to_string()
        })
        .detach();
        cx.on_blur(&focus, window, |field, _, cx| {
            cx.emit(TextFieldEvent::Blurred(field.line.text().to_string()));
            cx.notify();
        })
        .detach();
        Self {
            line: Line::new(text),
            placeholder: SharedString::default(),
            masked: false,
            font: None,
            height: theme::CONTROL_HEIGHT,
            restore: text.to_string(),
            focus,
            shaped: None,
            bounds: None,
            scroll: Pixels::ZERO,
            selecting: false,
        }
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Shows a bullet per character and refuses to copy: for secrets.
    pub fn secret(mut self) -> Self {
        self.masked = true;
        self
    }

    pub fn with_font(mut self, family: impl Into<SharedString>) -> Self {
        self.font = Some(family.into());
        self
    }

    pub fn with_height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    pub fn text(&self) -> &str {
        self.line.text()
    }

    /// Replaces the text without emitting an event; this is also the text Escape goes back to.
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.line.set_text(text);
        self.restore = text.to_string();
        cx.notify();
    }

    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    fn line(&self) -> &Line {
        &self.line
    }

    fn is_masked(&self) -> bool {
        self.masked
    }

    fn placeholder(&self) -> &SharedString {
        &self.placeholder
    }

    fn scroll(&self) -> Pixels {
        self.scroll
    }

    /// The composition range in displayed-string offsets.
    fn marked_display(&self) -> Option<Range<usize>> {
        let marked = self.line.marked()?;
        let at = |offset| self.line.display_offset(offset, self.masked);
        Some(at(marked.start)..at(marked.end))
    }

    /// Remembers what the element painted, for hit testing and IME bounds.
    fn painted(&mut self, line: ShapedLine, bounds: Bounds<Pixels>, scroll: Pixels) {
        self.shaped = Some(line);
        self.bounds = Some(bounds);
        self.scroll = scroll;
    }

    /// Runs a cursor or selection change on the line, then repaints.
    fn reselect(&mut self, change: fn(&mut Line), window: &Window, cx: &mut Context<Self>) {
        change(&mut self.line);
        self.selection_changed(window, cx);
    }

    fn selection_changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        window.notify_text_selection_changed(&self.focus);
        cx.notify();
    }

    fn text_changed(&mut self, window: &Window, cx: &mut Context<Self>) {
        window.notify_text_input_changed(&self.focus);
        cx.emit(TextFieldEvent::Changed(self.line.text().to_string()));
        cx.notify();
    }

    fn offset_at(&self, position: Point<Pixels>) -> usize {
        let (Some(bounds), Some(shaped)) = (&self.bounds, &self.shaped) else {
            return 0;
        };
        if self.line.text().is_empty() {
            return 0;
        }
        let shown = shaped.closest_index_for_x(position.x - bounds.left() + self.scroll);
        self.line.text_offset(shown, self.masked)
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        self.selecting = true;
        let offset = self.offset_at(event.position);
        match (event.click_count, event.modifiers.shift) {
            (2.., _) => self.line.select_all(),
            (_, true) => self.line.select_to(offset),
            _ => self.line.move_to(offset),
        }
        self.selection_changed(window, cx);
    }

    fn drag(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selecting {
            return;
        }
        self.line.select_to(self.offset_at(event.position));
        self.selection_changed(window, cx);
    }

    fn copy(&mut self, cx: &mut Context<Self>) -> bool {
        let selected = self.line.selected_text();
        if self.masked || selected.is_empty() {
            return false;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(selected.to_string()));
        true
    }

    fn cut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.copy(cx) {
            self.line.insert(None, "");
            self.text_changed(window, cx);
        }
    }

    fn paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        self.line.insert(None, &text.replace(['\r', '\n'], " "));
        self.text_changed(window, cx);
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        self.restore = self.line.text().to_string();
        cx.emit(TextFieldEvent::Submitted(self.restore.clone()));
    }

    /// Escape reverts an edit; with nothing to revert the key goes on to the dialog around.
    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.line.text() == self.restore {
            cx.propagate();
        } else {
            let restore = self.restore.clone();
            self.line.set_text(&restore);
            self.text_changed(window, cx);
        }
        cx.emit(TextFieldEvent::Cancelled);
    }

    fn delete(&mut self, backward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let changed = match backward {
            true => self.line.delete_backward(),
            false => self.line.delete_forward(),
        };
        match changed {
            true => self.text_changed(window, cx),
            false => window.play_system_bell(),
        }
    }
}
