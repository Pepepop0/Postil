//! The inside of a card: toolbar and the scrolling body.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use postil_host::{Card, Command, Component};

use super::card::CardState;
use super::cardui::HubUi;
use super::frame::element_id;
use super::hub::Hub;
use crate::render::{BodyCtx, CommandSink, button, render_components, render_toolbar};
use crate::theme;

impl Hub {
    pub fn card_body(&self, card: &CardState, cx: &Context<Self>) -> AnyElement {
        let hint = self
            .drop_hint
            .as_ref()
            .filter(|(owner, _)| *owner == card.id && cx.has_active_drag())
            .map(|(_, hint)| hint);
        let ctx = BodyCtx {
            scope: &card.id,
            outbox: card.outbox(),
            widgets: &card.widgets,
            app: cx,
            ui: Rc::new(HubUi {
                hub: cx.weak_entity(),
                card: card.id.clone(),
            }),
            drop_hint: hint,
            draggable: card.last_good.as_ref().is_some_and(accepts_row_drags),
            focus: card.focus.clone(),
        };
        let toolbar = card
            .last_good
            .as_ref()
            .and_then(|last| render_toolbar(&last.buttons, &ctx))
            .map(|row| {
                div()
                    .flex_shrink_0()
                    .px(px(theme::CARD_PAD_X))
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(theme::hairline())
                    .child(row)
            });
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .flex_col()
            .children(toolbar)
            .child(scrolling_body(card, &ctx))
            .into_any_element()
    }
}

/// Rows are draggable when the list is reorderable or some button accepts drops.
fn accepts_row_drags(card: &Card) -> bool {
    let drop_buttons = |buttons: &[postil_host::Button]| buttons.iter().any(|b| b.drop_target);
    drop_buttons(&card.buttons)
        || card.body.iter().any(|component| match component {
            Component::Items(spec) => spec.reorderable,
            Component::Buttons(buttons) => drop_buttons(buttons),
            _ => false,
        })
}

fn scrolling_body(card: &CardState, ctx: &BodyCtx) -> impl IntoElement {
    let mut content = Vec::new();
    if let Some(error) = &card.error {
        content.push(error_banner(card, error));
    }
    if let Some(last) = &card.last_good {
        content.extend(render_components(&last.body, ctx));
    }
    div()
        .id(element_id("body", &card.id))
        .flex_1()
        .min_h(px(0.0))
        .overflow_y_scroll()
        .px(px(theme::CARD_PAD_X))
        .py(px(theme::CARD_PAD_Y))
        .flex()
        .flex_col()
        .gap(px(theme::LIST_GAP))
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
        move |_, _, _| reload(&sink),
    );
    banner.child(div().flex().child(reload)).into_any_element()
}

fn reload(sink: &Rc<dyn CommandSink>) {
    sink.send(Command::Reload);
}
