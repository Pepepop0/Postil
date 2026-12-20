//! The editor view tree: ring, toolbar and the scrolling column of lines.

use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::line::{Frame, line_element};
use super::toolbar::toolbar;
use super::view::{EditorLook, TextEditor};
use crate::theme;

impl Render for TextEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        if !focused {
            self.shared.reveal.set(false);
        }
        self.shared.hits.borrow_mut().clear();
        if self.is_document() {
            self.line_styles();
        }
        let lines = self.lines(focused);
        let (ring, size, weight) = self.look_metrics(focused);
        div()
            .id(("text-editor", cx.entity_id()))
            .track_focus(&self.focus)
            .key_context(super::EDITOR_CONTEXT)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .size_full()
            .min_h(px(theme::EDITOR_TEXT_SIZE * 1.6))
            .flex()
            .flex_col()
            .px_1()
            .py_1()
            .border_1()
            .border_color(ring)
            .rounded(px(theme::RADIUS_CONTROL))
            .text_size(px(size))
            .font_weight(weight)
            .text_color(theme::text())
            .children(self.is_document().then(|| toolbar(cx)))
            .child(
                div()
                    .id(("text-editor-scroll", cx.entity_id()))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.shared.scroll)
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::on_context_menu))
                    .children(lines),
            )
            .children(self.render_menu(cx))
    }
}

impl TextEditor {
    /// Focus ring colour, text size and weight of the editor's look.
    fn look_metrics(&self, focused: bool) -> (gpui::Hsla, f32, gpui::FontWeight) {
        let ring = match (focused, self.look) {
            (_, EditorLook::Title) | (false, _) => gpui::transparent_black(),
            (true, _) => theme::accent_ring().into(),
        };
        match self.look {
            EditorLook::Title => (
                ring,
                theme::EDITOR_TEXT_SIZE * 1.75,
                theme::WEIGHT_EXTRA_BOLD,
            ),
            _ => (ring, theme::EDITOR_TEXT_SIZE, gpui::FontWeight::NORMAL),
        }
    }

    fn lines(&self, focused: bool) -> Vec<gpui::AnyElement> {
        let frame = Frame {
            text: self.buffer.text(),
            styles: self.styles.as_ref().filter(|_| self.is_document()),
            selection: self.buffer.selection(),
            caret: focused.then(|| self.buffer.cursor()),
            images: self.images.as_ref(),
            shared: &self.shared,
            placeholder: &self.placeholder,
        };
        self.buffer
            .lines()
            .enumerate()
            .map(|(index, (start, text))| line_element(&frame, index, start, text))
            .collect()
    }
}
