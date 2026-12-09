//! Renders the hub: the absolutely positioned 12-column grid.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::hub::Hub;
use crate::grid::Metrics;
use crate::theme;

impl Render for Hub {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width) - 2.0 * theme::GRID_PADDING;
        self.metrics = Metrics::for_width(width, theme::ROW_HEIGHT, theme::GRID_GAP);

        let (cards, rows) = self.card_elements(cx);
        let height = rows as f32 * (theme::ROW_HEIGHT + theme::GRID_GAP);

        let menu = self.render_menu(cx);
        div()
            .id("hub")
            .relative()
            .size_full()
            .bg(theme::background())
            .font_family(theme::font_family(cx))
            .text_color(theme::text())
            .on_mouse_move(cx.listener(|hub, event: &MouseMoveEvent, _, cx| hub.drag_to(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|hub, _, _, cx| hub.end_drag(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|hub, _, _, cx| hub.end_drag(cx)),
            )
            .child(
                div()
                    .id("hub-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .p(px(theme::GRID_PADDING))
                    .children(self.notices.iter().map(|notice| {
                        div()
                            .pb_2()
                            .text_color(theme::danger())
                            .child(notice.clone())
                    }))
                    .child(div().relative().w_full().h(px(height)).children(cards)),
            )
            .children(menu)
    }
}

impl Hub {
    /// Every card as an element plus the rows the grid needs. The card under the pointer
    /// comes last so it is drawn on top.
    fn card_elements(&self, cx: &mut Context<Self>) -> (Vec<AnyElement>, u32) {
        let mut cards = Vec::new();
        let mut rows = self.grid.rows();
        for card in &self.cards {
            let Some(rect) = self.display_rect(&card.id) else {
                continue;
            };
            rows = rows.max(rect.y + rect.h);
            let bounds = self.metrics.bounds(&rect);
            cards.push((self.moving(&card.id), self.render_card(card, bounds, cx)));
        }
        cards.sort_by_key(|(moving, _)| *moving);
        let mut elements: Vec<AnyElement> = cards.into_iter().map(|(_, card)| card).collect();
        if let Some(ghost) = self.resize_ghost() {
            rows = rows.max(ghost.y + ghost.h);
            elements.push(self.render_resize_ghost(ghost));
        }
        (elements, rows)
    }
}
