//! Draws the side panel of an expanded card.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use postil_host::{Drop, DropPosition, Event, SidePanel};

use super::rows::{PANEL_WIDTH, PanelRow, panel_rows};
use crate::app::{CardState, Hub};
use crate::icons::{Icon, icon};
use crate::render::{Outbox, RowDrag};
use crate::theme;
use crate::widgets::{TooltipExt, scrollbar};

const HEADER_HEIGHT: f32 = 40.0;
const ROW_HEIGHT: f32 = 28.0;
const ROW_MARGIN: f32 = 6.0;
const ROW_LEFT_PAD: f32 = 8.0;
const CHEVRON_SLOT: f32 = 16.0;
const DOT_SIZE: f32 = 6.0;
const COLLAPSE_HINT: &str = "Ocultar painel";

impl Hub {
    pub(crate) fn render_side_panel(
        &self,
        card: &CardState,
        panel: &SidePanel,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let outbox = card.outbox();
        let rows = panel_rows(&panel.nodes)
            .into_iter()
            .enumerate()
            .map(|(ix, row)| row_element(&card.id, ix, row, &outbox));
        div()
            .id(scoped("side-panel", &card.id, None))
            .w(px(PANEL_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .pt(px(theme::SPACE_12))
            .bg(theme::bg_app())
            .border_r_1()
            .border_color(theme::border())
            .child(self.panel_header(card, &panel.title, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(
                        div()
                            .id(scoped("side-panel-rows", &card.id, None))
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&card.sidebar_scroll)
                            .px(px(ROW_MARGIN))
                            .py(px(theme::SPACE_4))
                            .flex()
                            .flex_col()
                            .children(rows),
                    )
                    .child(scrollbar(
                        scoped("side-panel-scroll", &card.id, None),
                        &card.sidebar_scroll,
                    )),
            )
            .into_any_element()
    }

    fn panel_header(
        &self,
        card: &CardState,
        title: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = card.id.clone();
        div()
            .h(px(HEADER_HEIGHT))
            .flex_shrink_0()
            .px(px(theme::SPACE_16))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(theme::TEXT_SIZE))
                    .font_weight(theme::WEIGHT_SEMIBOLD)
                    .text_color(theme::text_1())
                    .child(title.to_string()),
            )
            .child(
                div()
                    .id(scoped("side-panel-collapse", &card.id, None))
                    .size(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.0))
                    .text_color(theme::text_3())
                    .cursor_pointer()
                    .hover(|style| style.bg(theme::state_hover()))
                    .tooltip_text(COLLAPSE_HINT)
                    .on_click(
                        cx.listener(move |hub, _, _, cx| hub.set_sidebar_collapsed(&id, true, cx)),
                    )
                    .child(icon(Icon::Panel, 15.0, theme::text_3())),
            )
    }
}

fn scoped(kind: &str, card: &str, index: Option<usize>) -> SharedString {
    match index {
        Some(ix) => format!("{kind}-{card}-{ix}").into(),
        None => format!("{kind}-{card}").into(),
    }
}

fn row_element(card: &str, ix: usize, row: PanelRow, outbox: &Outbox) -> AnyElement {
    let text = if row.selected {
        theme::text_1()
    } else {
        theme::text_2()
    };
    let wrapper = div()
        .id(scoped("node", card, Some(ix)))
        .h(px(ROW_HEIGHT))
        .flex_shrink_0()
        .flex()
        .items_center()
        .pl(px(ROW_LEFT_PAD + row.indent))
        .pr(px(ROW_LEFT_PAD))
        .rounded(px(theme::RADIUS_CHIP))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(text)
        .when(row.selected, |el| {
            el.bg(theme::state_selected())
                .font_weight(theme::WEIGHT_MEDIUM)
        })
        .when(!row.selected, |el| {
            el.hover(|style| style.bg(theme::state_hover()))
        })
        .child(chevron_slot(card, ix, &row, outbox))
        .child(label_area(card, ix, &row, outbox));
    drop_target(wrapper, card, &row, outbox).into_any_element()
}

fn chevron_slot(card: &str, ix: usize, row: &PanelRow, outbox: &Outbox) -> impl IntoElement {
    let slot = div()
        .id(scoped("node-toggle", card, Some(ix)))
        .w(px(CHEVRON_SLOT))
        .h_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .text_color(theme::text_3());
    let Some(expanded) = row.chevron else {
        return slot;
    };
    let (id, outbox) = (row.id.clone(), outbox.clone());
    let glyph = if expanded {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    slot.cursor_pointer()
        .on_click(move |_, _, cx| outbox.send(Event::NodeToggled(id.clone()), cx))
        .child(icon(glyph, theme::ICON_SIZE_SMALL, theme::text_3()))
}

fn label_area(card: &str, ix: usize, row: &PanelRow, outbox: &Outbox) -> impl IntoElement {
    let (id, outbox) = (row.id.clone(), outbox.clone());
    div()
        .id(scoped("node-label", card, Some(ix)))
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .flex()
        .items_center()
        .gap(px(theme::SPACE_6))
        .cursor_pointer()
        .on_click(move |_, _, cx| outbox.send(Event::NodeClicked(id.clone()), cx))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .child(row.label.clone()),
        )
        .children(row.dot.map(|color| {
            div()
                .size(px(DOT_SIZE))
                .flex_shrink_0()
                .rounded_full()
                .bg(color)
        }))
        .children(row.count.clone().map(|count| {
            div()
                .flex_shrink_0()
                .text_size(px(theme::META_TEXT_SIZE))
                .text_color(theme::text_3())
                .child(count)
        }))
}

/// Dropped list rows of the same card land "onto" the node.
fn drop_target(
    wrapper: gpui::Stateful<gpui::Div>,
    card: &str,
    row: &PanelRow,
    outbox: &Outbox,
) -> gpui::Stateful<gpui::Div> {
    if !row.drop_target {
        return wrapper;
    }
    let (card, target, outbox) = (card.to_string(), row.id.clone(), outbox.clone());
    wrapper
        .drag_over::<RowDrag>(|style, _, _, _| style.bg(theme::accent_fill()))
        .on_drop(move |drag: &RowDrag, _, cx| {
            if drag.card != card {
                return;
            }
            let dropped = Drop {
                item: drag.item.clone(),
                target: target.clone(),
                position: DropPosition::Onto,
            };
            outbox.send(Event::Dropped(dropped), cx);
        })
}
