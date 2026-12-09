//! Button chips: the `Buttons` component and the toolbar row of a card.

use gpui::{
    AnyElement, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use postil_host::{Button, Drop, DropPosition, Event};

use super::components::BodyCtx;
use super::rowdrag::RowDrag;
use crate::theme;

const CHIP_HEIGHT: f32 = 26.0;

/// A wrapping row of chips. `scope` keeps the element ids of different rows apart.
pub fn chip_row(buttons: &[Button], scope: SharedString, ctx: &BodyCtx) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(theme::LIST_GAP))
        .children(
            buttons
                .iter()
                .enumerate()
                .map(|(i, b)| chip(b, ElementId::from((scope.clone(), i)), ctx)),
        )
        .into_any_element()
}

fn chip(button: &Button, id: ElementId, ctx: &BodyCtx) -> AnyElement {
    let accent = button.color.as_deref().and_then(theme::palette_color);
    let (fill, text) = match (button.active, accent) {
        (true, Some(c)) => (theme::tint(c, 0.28), theme::text()),
        (true, None) => (theme::accent_fill(), theme::accent()),
        (false, _) => (theme::button(), theme::text()),
    };
    let weight = if button.active {
        theme::WEIGHT_BOLD
    } else {
        theme::WEIGHT_SEMIBOLD
    };
    let send = ctx.sender();
    let action = button.id.clone();
    let element = div()
        .id(id)
        .h(px(CHIP_HEIGHT))
        .px(px(10.0))
        .flex()
        .items_center()
        .gap_1()
        .rounded(px(theme::RADIUS_CONTROL))
        .bg(fill)
        .text_size(px(theme::SUBTITLE_TEXT_SIZE))
        .font_weight(weight)
        .text_color(text)
        .cursor_pointer()
        .hover(|style| style.bg(theme::button_hover()))
        .on_click(move |_, _, cx| send(Event::Action(action.clone()), cx))
        .children(accent.map(dot))
        .child(button.label.clone());
    if button.drop_target {
        return drop_target(element, button, ctx);
    }
    element.into_any_element()
}

fn dot(color: gpui::Rgba) -> impl IntoElement {
    div().size(px(7.0)).rounded_full().bg(color)
}

fn drop_target(chip: gpui::Stateful<gpui::Div>, button: &Button, ctx: &BodyCtx) -> AnyElement {
    let (card, target, send) = (ctx.scope.to_string(), button.id.clone(), ctx.sender());
    chip.drag_over::<RowDrag>(|style, _, _, _| style.bg(theme::accent_fill()))
        .on_drop(move |drag: &RowDrag, _, cx| {
            if drag.card != card {
                return;
            }
            send(
                Event::Dropped(Drop {
                    item: drag.item.clone(),
                    target: target.clone(),
                    position: DropPosition::Onto,
                }),
                cx,
            );
        })
        .into_any_element()
}
