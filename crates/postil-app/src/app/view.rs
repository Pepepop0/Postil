//! Renders the hub: the absolutely positioned 12-column grid.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, MouseMoveEvent,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::header::collapse_on_escape;
use super::hub::Hub;
use super::organize::on_key_captured;
use crate::actions::{OpenPalette, OpenSettings};
use crate::chrome::edge_zones;
use crate::empty_hub::start_guide;
use crate::grid::Metrics;
use crate::settings::Page;
use crate::theme;

impl Render for Hub {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = f32::from(window.viewport_size().width) - 2.0 * theme::GRID_PADDING;
        self.metrics = Metrics::for_width(width, theme::ROW_HEIGHT, theme::GRID_GAP);

        let (cards, rows) = self.card_elements(cx);
        let rows = self.canvas_rows(rows);
        let guides = self.organize_guides(rows);
        let height = rows as f32 * (theme::ROW_HEIGHT + theme::GRID_GAP);
        let edges = (!window.is_maximized()).then(|| edge_zones(self.window_actions()));

        let expanded = self.render_expanded(window, cx);
        let menu = self.render_menu(cx);
        let start =
            self.shows_start_guide().then(|| {
                start_guide(cx.listener(|hub, _, window, cx| {
                    hub.open_settings_on(Page::Extensions, window, cx)
                }))
            });
        div()
            .id("hub")
            .key_context("Hub")
            .track_focus(&self.root_focus)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::background())
            .font_family(self.font.clone())
            .text_color(theme::text())
            .on_action(
                cx.listener(|hub, _: &OpenSettings, window, cx| hub.open_settings(window, cx)),
            )
            .on_action(cx.listener(|hub, _: &OpenPalette, window, cx| hub.open_palette(window, cx)))
            .capture_key_down(cx.listener(on_key_captured))
            .on_key_down(cx.listener(collapse_on_escape))
            .on_mouse_move(cx.listener(|hub, event: &MouseMoveEvent, _, cx| hub.drag_to(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|hub, _, _, cx| hub.end_drag(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|hub, _, _, cx| hub.end_drag(cx)),
            )
            .child(self.topbar.clone())
            .child(
                div()
                    .id("hub-scroll")
                    .flex_1()
                    .min_h(px(0.0))
                    .overflow_y_scroll()
                    .pt(px(theme::CANVAS_TOP - theme::TOPBAR_HEIGHT))
                    .px(px(theme::GRID_PADDING))
                    .pb(px(theme::GRID_PADDING))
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
                            .children(guides)
                            .children(cards),
                    ),
            )
            .children(start)
            .children(expanded)
            .children(menu)
            .children(self.organize_pill(cx))
            .children(self.settings.as_ref().map(|open| open.dialog.clone()))
            .children(self.palette_dialog())
            .children(edges.into_iter().flatten())
    }
}

impl Hub {
    /// Every card as an element plus the rows the grid needs. A card being moved follows the
    /// pointer and comes last, over the cells its drop would take.
    fn card_elements(&self, cx: &mut Context<Self>) -> (Vec<AnyElement>, u32) {
        let mut rows = self.grid.rows();
        let proposal = self.active_drag.as_ref().and_then(|a| a.proposal);
        rows = proposal.map_or(rows, |rect| rows.max(rect.y + rect.h));
        let mut elements = Vec::new();
        let mut floating = None;
        for card in self
            .cards
            .iter()
            .filter(|c| Some(&c.id) != self.expanded.as_ref())
        {
            let Some(rect) = self.display_rect(&card.id) else {
                continue;
            };
            rows = rows.max(rect.y + rect.h);
            match self.floating_bounds(&card.id) {
                Some(bounds) => floating = Some(self.render_card(card, bounds, cx)),
                None => {
                    let bounds = self.metrics.bounds(&rect);
                    elements.push(self.render_card(card, bounds, cx));
                }
            }
        }
        elements.extend(self.drag_layers());
        elements.extend(floating);
        (elements, rows)
    }

    /// Whether the canvas shows the start guide: no card and not organizing.
    pub fn shows_start_guide(&self) -> bool {
        self.cards.is_empty() && !self.organize
    }
}
