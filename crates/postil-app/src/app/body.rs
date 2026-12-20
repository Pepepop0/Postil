//! The inside of a card: toolbar and the scrolling body.

use std::rc::Rc;

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px,
};
use postil_host::{Card, Component};

use crate::panel::BodyColumns;

use super::card::CardState;
use super::cardui::HubUi;
use super::frame::element_id;
use super::hub::Hub;
use crate::render::{BodyCtx, button, render_components_from, render_toolbar};
use crate::theme;

impl Hub {
    /// `width` is the card's width, which sizes the list column of an expanded card.
    pub fn card_body(&self, card: &CardState, width: f32, cx: &Context<Self>) -> AnyElement {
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
            density: self.density,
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
            .child(self.columns(card, width, &ctx, cx))
            .into_any_element()
    }

    fn columns(
        &self,
        card: &CardState,
        width: f32,
        ctx: &BodyCtx,
        cx: &Context<Self>,
    ) -> AnyElement {
        let expanded = self.expanded.as_deref() == Some(card.id.as_str());
        let layout = card.last_good.as_ref().map_or(BodyColumns::Single, |last| {
            BodyColumns::for_card(last, expanded, width)
        });
        let BodyColumns::Two { list } = layout else {
            return scrolling_body(card, Column::Body, ctx, cx).into_any_element();
        };
        div()
            .flex_1()
            .min_h(px(0.0))
            .flex()
            .child(
                div()
                    .w(px(list))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .border_r_1()
                    .border_color(theme::hairline())
                    .child(scrolling_body(card, Column::Body, ctx, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .child(scrolling_body(card, Column::Detail, ctx, cx)),
            )
            .into_any_element()
    }
}

/// Which of the card's component lists a scrolling area shows.
#[derive(Clone, Copy)]
enum Column {
    Body,
    Detail,
}

/// Rows are draggable when the list is reorderable or some button accepts drops.
fn accepts_row_drags(card: &Card) -> bool {
    let drop_buttons = |buttons: &[postil_host::Button]| buttons.iter().any(|b| b.drop_target);
    let drop_nodes = card
        .side_panel
        .as_ref()
        .is_some_and(|panel| panel.nodes.iter().any(|node| node.drop_target));
    drop_nodes
        || drop_buttons(&card.buttons)
        || card.body.iter().any(|component| match component {
            Component::Items(spec) => spec.reorderable,
            Component::Buttons(buttons) => drop_buttons(buttons),
            _ => false,
        })
}

fn scrolling_body(
    card: &CardState,
    column: Column,
    ctx: &BodyCtx,
    cx: &Context<Hub>,
) -> impl IntoElement {
    let mut content = Vec::new();
    if let (Column::Body, Some(error)) = (column, &card.error) {
        content.push(error_banner(card, error, cx));
    }
    if let Some(last) = &card.last_good {
        content.extend(match column {
            Column::Body => render_components_from(&last.body, 0, ctx),
            Column::Detail => render_components_from(&last.detail, last.body.len(), ctx),
        });
    }
    let kind = match column {
        Column::Body => "body",
        Column::Detail => "detail",
    };
    div()
        .id(element_id(kind, &card.id))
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

fn error_banner(card: &CardState, message: &str, cx: &Context<Hub>) -> AnyElement {
    let banner = div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_color(theme::danger()).child(message.to_string()));
    if card.sink.is_none() {
        return banner.into_any_element();
    }
    let id = card.id.clone();
    let reload = button(
        element_id("reload", &card.id),
        "Recarregar",
        cx.listener(move |hub, _, _, cx| hub.reload_card(&id, cx)),
    );
    banner.child(div().flex().child(reload)).into_any_element()
}
