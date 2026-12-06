//! One card: title bar (drag to move), body and the resize handle.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px,
};
use postil_host::Command;

use super::card::CardState;
use super::hub::{DragStart, Hub};
use crate::grid::{DragKind, PixelRect};
use crate::render::{BodyCtx, button, render_buttons, render_components};
use crate::theme;

impl Hub {
    pub fn render_card(
        &self,
        card: &CardState,
        bounds: PixelRect,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dragging = self.dragging(&card.id);
        let blocked = dragging && !self.drop_is_free(&card.id);
        let border = match (dragging, blocked) {
            (_, true) => theme::danger(),
            (true, false) => theme::accent(),
            _ => theme::border(),
        };
        div()
            .id(element_id("card", &card.id))
            .absolute()
            .left(px(bounds.left))
            .top(px(bounds.top))
            .w(px(bounds.width))
            .h(px(bounds.height))
            .flex()
            .flex_col()
            .bg(theme::card())
            .border_1()
            .border_color(border)
            .rounded_lg()
            .overflow_hidden()
            .child(self.title_bar(card, cx))
            .child(body(card))
            .child(self.resize_handle(card, cx))
            .into_any_element()
    }

    fn title_bar(&self, card: &CardState, cx: &mut Context<Self>) -> impl IntoElement {
        let id = card.id.clone();
        div()
            .id(element_id("title", &card.id))
            .h(px(theme::TITLE_BAR_HEIGHT))
            .flex_shrink_0()
            .px_3()
            .flex()
            .items_center()
            .bg(theme::title_bar())
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(theme::muted())
            .cursor_move()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |hub, event: &MouseDownEvent, _, cx| {
                    hub.begin_drag(
                        DragStart {
                            id: &id,
                            kind: DragKind::Move,
                            origin: event.position,
                        },
                        cx,
                    )
                }),
            )
            .child(card.display_title().to_string())
    }

    fn resize_handle(&self, card: &CardState, cx: &mut Context<Self>) -> impl IntoElement {
        let id = card.id.clone();
        div()
            .id(element_id("resize", &card.id))
            .absolute()
            .right_0()
            .bottom_0()
            .size(px(theme::RESIZE_HANDLE))
            .bg(theme::border())
            .cursor_nwse_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |hub, event: &MouseDownEvent, _, cx| {
                    hub.begin_drag(
                        DragStart {
                            id: &id,
                            kind: DragKind::Resize,
                            origin: event.position,
                        },
                        cx,
                    )
                }),
            )
    }

    fn drop_is_free(&self, id: &str) -> bool {
        self.display_rect(id)
            .is_none_or(|rect| self.grid.is_free(id, &rect))
    }
}

fn body(card: &CardState) -> impl IntoElement {
    let ctx = BodyCtx {
        scope: &card.id,
        sink: card.sink.clone(),
        widgets: &card.widgets,
    };
    let mut content = Vec::new();
    if let Some(error) = &card.error {
        content.push(error_banner(card, error));
    }
    if let Some(last) = &card.last_good {
        content.extend(render_components(&last.body, &ctx));
        content.extend(render_buttons(&last.buttons, &ctx));
    }
    div()
        .id(element_id("body", &card.id))
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .text_size(px(theme::TEXT_SIZE))
        .text_color(theme::text())
        .children(content)
}

fn error_banner(card: &CardState, message: &str) -> AnyElement {
    let banner = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_color(theme::danger()).child(message.to_string()));
    let Some(sink) = card.sink.clone() else {
        return banner.into_any_element();
    };
    let reload = button(
        element_id("reload", &card.id),
        "Recarregar",
        move |_, _, _| sink.send(Command::Reload),
    );
    banner.child(div().flex().child(reload)).into_any_element()
}

fn element_id(kind: &str, card_id: &str) -> SharedString {
    format!("{kind}-{card_id}").into()
}
