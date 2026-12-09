//! Mouse handling: click places the caret, drag selects, double click selects a word,
//! triple click a line, Shift+click extends.

use gpui::{Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Window, px};

use super::motion::{line_end, line_start, word_range};
use super::view::TextEditor;

/// Pixels scrolled per mouse event while dragging past the viewport edge.
const DRAG_SCROLL: f32 = 18.0;

impl TextEditor {
    pub(super) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus);
        let Some(at) = self.shared.hit_test(event.position) else {
            return;
        };
        let text = self.buffer.text();
        self.dragging = false;
        match event.click_count {
            1 if event.modifiers.shift => self.buffer.extend_to(at),
            1 => self.buffer.place_cursor(at),
            2 => self.buffer.select_range(word_range(text, at)),
            _ => self
                .buffer
                .select_range(line_start(text, at)..line_end(text, at)),
        }
        self.dragging = event.click_count == 1;
        cx.notify();
    }

    pub(super) fn on_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.dragging {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.dragging = false;
            return;
        }
        self.scroll_towards(event);
        if let Some(at) = self.shared.hit_test(event.position) {
            self.buffer.extend_to(at);
            cx.notify();
        }
    }

    pub(super) fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.dragging = false;
    }

    /// Dragging above or below the text scrolls it.
    fn scroll_towards(&self, event: &MouseMoveEvent) {
        let view = self.shared.scroll.bounds();
        let mut offset = self.shared.scroll.offset();
        if event.position.y < view.top() {
            offset.y += px(DRAG_SCROLL);
        } else if event.position.y > view.bottom() {
            offset.y -= px(DRAG_SCROLL);
        } else {
            return;
        }
        let floor = -self.shared.scroll.max_offset().height;
        offset.y = offset.y.clamp(floor, px(0.0));
        self.shared.scroll.set_offset(offset);
    }
}
