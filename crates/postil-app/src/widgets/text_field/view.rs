//! Rendering of the field and the wiring of its actions.

use gpui::prelude::FluentBuilder;
use gpui::{
    Context, CursorStyle, Div, InteractiveElement, IntoElement, MouseButton, MouseUpEvent,
    ParentElement, Render, Stateful, Styled, Window, div, px,
};

use super::TextField;
use super::element::TextElement;
use super::keys::{
    Backspace, CONTEXT, Cancel, CopySelection, CutSelection, Delete, End, Home, Left, PasteText,
    Right, SelectAll, SelectEnd, SelectHome, SelectLeft, SelectRight, Submit,
};
use super::line::Line;
use crate::theme;

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let field = div()
            .id(("text-field", cx.entity_id()))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .h(px(self.height))
            .px(px(theme::SPACE_8))
            .flex()
            .items_center()
            .overflow_hidden()
            .rounded(px(theme::RADIUS_CHIP))
            .bg(theme::bg_field())
            .border_1()
            .border_color(match focused {
                true => theme::accent_soft_border(),
                false => theme::border(),
            })
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(theme::text_1())
            .cursor(CursorStyle::IBeam)
            .when_some(self.font.clone(), |field, family| field.font_family(family))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_move(cx.listener(Self::drag))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::release))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::release));
        let field = self.with_selection_actions(field, cx);
        let field = self.with_edit_actions(field, cx);
        field.child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .child(TextElement { field: cx.entity() }),
        )
    }
}

impl TextField {
    fn release(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    fn with_selection_actions(
        &self,
        field: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        field
            .on_action(cx.listener(|f, _: &Left, w, c| f.reselect(Line::move_left, w, c)))
            .on_action(cx.listener(|f, _: &Right, w, c| f.reselect(Line::move_right, w, c)))
            .on_action(cx.listener(|f, _: &SelectLeft, w, c| f.reselect(Line::select_left, w, c)))
            .on_action(cx.listener(|f, _: &SelectRight, w, c| f.reselect(Line::select_right, w, c)))
            .on_action(cx.listener(|f, _: &SelectAll, w, c| f.reselect(Line::select_all, w, c)))
            .on_action(cx.listener(|f, _: &Home, w, c| f.reselect(Line::home, w, c)))
            .on_action(cx.listener(|f, _: &End, w, c| f.reselect(Line::end, w, c)))
            .on_action(cx.listener(|f, _: &SelectHome, w, c| f.reselect(Line::select_home, w, c)))
            .on_action(cx.listener(|f, _: &SelectEnd, w, c| f.reselect(Line::select_end, w, c)))
    }

    fn with_edit_actions(&self, field: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        field
            .on_action(cx.listener(|f, _: &Backspace, w, c| f.delete(true, w, c)))
            .on_action(cx.listener(|f, _: &Delete, w, c| f.delete(false, w, c)))
            .on_action(cx.listener(|f, _: &CopySelection, _, c| {
                f.copy(c);
            }))
            .on_action(cx.listener(|f, _: &CutSelection, w, c| f.cut(w, c)))
            .on_action(cx.listener(|f, _: &PasteText, w, c| f.paste(w, c)))
            .on_action(cx.listener(|f, _: &Submit, _, c| f.submit(c)))
            .on_action(cx.listener(|f, _: &Cancel, w, c| f.cancel(w, c)))
    }
}
