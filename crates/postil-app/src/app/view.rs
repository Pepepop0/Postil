//! Renders the hub: the absolutely positioned 12-column grid.

use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::hub::Hub;
use crate::grid::Metrics;
use crate::theme;

impl Render for Hub {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width) - 2.0 * theme::GRID_PADDING;
        self.metrics = Metrics::for_width(width, theme::ROW_HEIGHT, theme::GRID_GAP);

        let mut cards = Vec::new();
        let mut rows = self.grid.rows();
        for card in &self.cards {
            let Some(rect) = self.display_rect(&card.id) else {
                continue;
            };
            rows = rows.max(rect.y + rect.h);
            let bounds = self.metrics.bounds(&rect);
            cards.push((self.dragging(&card.id), self.render_card(card, bounds, cx)));
        }
        // The card under the pointer is drawn last so it stays on top.
        cards.sort_by_key(|(dragging, _)| *dragging);
        let height = rows as f32 * (theme::ROW_HEIGHT + theme::GRID_GAP);

        div()
            .id("hub")
            .size_full()
            .overflow_y_scroll()
            .p(px(theme::GRID_PADDING))
            .bg(theme::background())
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
            .children(self.notices.iter().map(|notice| {
                div()
                    .pb_2()
                    .text_color(theme::danger())
                    .child(notice.clone())
            }))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(height))
                    .children(cards.into_iter().map(|(_, card)| card)),
            )
    }
}
