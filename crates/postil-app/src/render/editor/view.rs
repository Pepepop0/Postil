//! GPUI view over `TextBuffer`: key handling, focus, caret and debounced change events.

use std::time::Duration;

use gpui::{
    Context, EventEmitter, FocusHandle, Focusable, HighlightStyle, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Render, StatefulInteractiveElement, Styled,
    StyledText, Subscription, Task, Window, div, px,
};

use super::buffer::TextBuffer;
use crate::theme;

/// Quiet time after the last edit before `EditorEvent::Changed` is emitted.
pub const DEBOUNCE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    SingleLine,
    MultiLine,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorEvent {
    /// The full text, sent 500 ms after the last edit and immediately when focus is lost.
    Changed(String),
}

pub struct TextEditor {
    focus: FocusHandle,
    buffer: TextBuffer,
    mode: EditorMode,
    /// Edits not yet reported through `EditorEvent::Changed`.
    dirty: bool,
    debounce: Option<Task<()>>,
    _blur: Subscription,
}

impl EventEmitter<EditorEvent> for TextEditor {}

impl Focusable for TextEditor {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextEditor {
    pub fn new(text: &str, mode: EditorMode, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let blur = cx.on_blur(&focus, window, |editor, _, cx| {
            editor.debounce = None;
            editor.flush(cx);
        });
        Self {
            focus,
            buffer: TextBuffer::new(text),
            mode,
            dirty: false,
            debounce: None,
            _blur: blur,
        }
    }

    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    pub fn cursor(&self) -> usize {
        self.buffer.cursor()
    }

    /// Adopts text coming from the extension, unless the user is editing: the editor
    /// is the source of truth while it has focus or unreported edits.
    pub fn sync_external(&mut self, text: &str, window: &Window, cx: &mut Context<Self>) {
        let editing = self.dirty || self.focus.is_focused(window);
        if editing || self.buffer.text() == text {
            return;
        }
        self.buffer.set_text(text);
        cx.notify();
    }

    fn flush(&mut self, cx: &mut Context<Self>) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        cx.emit(EditorEvent::Changed(self.buffer.text().to_string()));
    }

    fn schedule_flush(&mut self, cx: &mut Context<Self>) {
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            // An Err means the editor was dropped meanwhile: nothing left to report.
            let _ = this.update(cx, |editor, cx| editor.flush(cx));
        }));
    }

    fn edit(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut TextBuffer) -> bool) {
        if !change(&mut self.buffer) {
            return;
        }
        self.dirty = true;
        self.schedule_flush(cx);
        cx.notify();
    }

    fn navigate(&mut self, cx: &mut Context<Self>, motion: impl FnOnce(&mut TextBuffer)) {
        motion(&mut self.buffer);
        cx.notify();
    }

    fn type_text(&mut self, typed: Option<&str>, cx: &mut Context<Self>) {
        let Some(typed) = typed.filter(|t| !t.chars().any(char::is_control)) else {
            return;
        };
        self.edit(cx, |buffer| buffer.insert_str(typed));
    }

    fn paste(&mut self, cx: &mut Context<Self>) {
        let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
            return;
        };
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let text = match self.mode {
            EditorMode::MultiLine => text,
            EditorMode::SingleLine => text.replace('\n', " "),
        };
        self.edit(cx, |buffer| buffer.insert_str(&text));
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let multi = self.mode == EditorMode::MultiLine;
        let command = key.modifiers.control || key.modifiers.platform;
        match (command, key.key.as_str()) {
            (true, "v") => self.paste(cx),
            (true, _) => {}
            (false, "backspace") => self.edit(cx, TextBuffer::backspace),
            (false, "delete") => self.edit(cx, TextBuffer::delete),
            (false, "enter") if multi => self.edit(cx, TextBuffer::insert_newline),
            (false, "left") => self.navigate(cx, TextBuffer::move_left),
            (false, "right") => self.navigate(cx, TextBuffer::move_right),
            (false, "up") if multi => self.navigate(cx, TextBuffer::move_up),
            (false, "down") if multi => self.navigate(cx, TextBuffer::move_down),
            (false, "home") => self.navigate(cx, TextBuffer::move_home),
            (false, "end") => self.navigate(cx, TextBuffer::move_end),
            (false, _) => self.type_text(key.key_char.as_deref(), cx),
        }
    }

    /// One document line, with the caret drawn as a highlighted cell when focused.
    fn line(&self, start: usize, line: &str, focused: bool) -> StyledText {
        let cursor = self.buffer.cursor();
        let on_this_line = focused && cursor >= start && cursor <= start + line.len();
        let mut shown = line.to_string();
        let mut highlights = Vec::new();
        if on_this_line {
            let at = cursor - start;
            let width = line[at..].chars().next().map_or(0, char::len_utf8);
            if width == 0 {
                shown.push(' ');
            }
            highlights.push((at..at + width.max(1), caret_style()));
        } else if shown.is_empty() {
            shown.push(' ');
        }
        StyledText::new(shown).with_highlights(highlights)
    }
}

fn caret_style() -> HighlightStyle {
    HighlightStyle {
        color: Some(theme::background().into()),
        background_color: Some(theme::caret().into()),
        ..Default::default()
    }
}

impl Render for TextEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let border = if focused {
            theme::accent()
        } else {
            theme::border()
        };
        let lines: Vec<StyledText> = self
            .buffer
            .lines()
            .map(|(start, line)| self.line(start, line, focused))
            .collect();
        div()
            .id(("text-editor", cx.entity_id()))
            .track_focus(&self.focus)
            .key_context("TextEditor")
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|editor, _, window, _| window.focus(&editor.focus)),
            )
            .size_full()
            .min_h(px(theme::TEXT_SIZE * 1.6))
            .overflow_y_scroll()
            .px_2()
            .py_1()
            .bg(theme::input_background())
            .border_1()
            .border_color(border)
            .rounded_md()
            .text_size(px(theme::TEXT_SIZE))
            .text_color(theme::text())
            .children(lines.into_iter().map(|line| div().w_full().child(line)))
    }
}
