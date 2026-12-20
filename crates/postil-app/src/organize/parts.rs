//! Small pieces of the organize look: card decorations, drop cells and the size hint.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, InteractiveElement, IntoElement, ParentElement, Rgba, Styled, Svg, div, px,
};

use crate::grid::{Metrics, PixelRect, Rect};
use crate::icons::{Icon, icon};
use crate::theme;

const HANDLE_SIZE: f32 = 12.0;
const HANDLE_HIT: f32 = 14.0;
const HINT_WIDTH: f32 = 54.0;
const HINT_HEIGHT: f32 = 24.0;
const HINT_GAP: f32 = 10.0;
const DRAG_ICON_SIZE: f32 = 16.0;
const CELL_RADIUS: f32 = 6.0;
/// Content of a card at rest in organize mode.
const DIMMED: f32 = 0.5;

/// The icon at the right end of a card header: the header is the drag area.
pub fn drag_icon() -> Svg {
    icon(Icon::Grip, DRAG_ICON_SIZE).text_color(theme::text_2())
}

/// How card content looks and behaves in organize mode.
#[derive(Debug, Clone, Copy)]
pub struct Inert {
    /// Half opacity; the card being dragged shows at full opacity.
    pub dimmed: bool,
    /// The content swallows the pointer. It must not during a drag, or the hub would stop
    /// seeing the pointer whenever it passes over a card.
    pub blocks_pointer: bool,
}

/// Wraps card content so it ignores clicks.
pub fn inert(content: AnyElement, look: Inert) -> AnyElement {
    div()
        .relative()
        .flex_1()
        .min_h(px(0.0))
        .flex()
        .flex_col()
        .when(look.dimmed, |wrapper| wrapper.opacity(DIMMED))
        .child(content)
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .when(look.blocks_pointer, |cover| cover.occlude()),
        )
        .into_any_element()
}

/// The hit area and the 12 px accent square in the bottom-right corner of a card.
pub fn resize_handle() -> gpui::Div {
    div()
        .absolute()
        .right_0()
        .bottom_0()
        .size(px(HANDLE_HIT))
        .cursor_nwse_resize()
        .child(
            div()
                .absolute()
                .right(px(1.0))
                .bottom(px(1.0))
                .size(px(HANDLE_SIZE))
                .rounded(px(3.0))
                .bg(theme::accent())
                .border_2()
                .border_color(theme::background()),
        )
}

/// The size a card had before a resize: a gray dashed outline.
pub fn previous_size_outline(bounds: PixelRect) -> AnyElement {
    positioned(bounds)
        .rounded(px(theme::RADIUS_CARD))
        .border_1()
        .border_dashed()
        .border_color(theme::border_strong())
        .into_any_element()
}

/// The `w × h` label under the handle while resizing.
pub fn size_hint(bounds: PixelRect, rect: &Rect) -> AnyElement {
    div()
        .absolute()
        .left(px(bounds.left + bounds.width - HINT_WIDTH))
        .top(px(bounds.top + bounds.height + HINT_GAP))
        .w(px(HINT_WIDTH))
        .h(px(HINT_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme::RADIUS_CHIP))
        .bg(theme::bg_popover())
        .border_1()
        .border_color(theme::border_strong())
        .font_family(theme::CODE_FONT)
        .text_size(px(theme::MONO_TEXT_SIZE))
        .font_weight(theme::WEIGHT_MEDIUM)
        .text_color(theme::text_1())
        .child(size_label(rect))
        .into_any_element()
}

/// Columns × rows, as the hint shows them.
pub fn size_label(rect: &Rect) -> String {
    format!("{} × {}", rect.w, rect.h)
}

/// The cells a drop would take: accent (or `color`) at 12% with an outline the size of the card.
pub fn target_cells(metrics: &Metrics, rect: &Rect, color: Rgba) -> Vec<AnyElement> {
    let cells = (rect.y..rect.y + rect.h).flat_map(|row| {
        (rect.x..rect.x + rect.w).map(move |column| Rect {
            x: column,
            y: row,
            w: 1,
            h: 1,
        })
    });
    let mut layers: Vec<AnyElement> = cells
        .map(|cell| {
            positioned(metrics.bounds(&cell))
                .rounded(px(CELL_RADIUS))
                .bg(theme::tint(color, 0.12))
                .into_any_element()
        })
        .collect();
    layers.push(
        positioned(metrics.bounds(rect))
            .rounded(px(theme::RADIUS_CARD))
            .border_1()
            .border_color(color)
            .into_any_element(),
    );
    layers
}

fn positioned(bounds: PixelRect) -> gpui::Div {
    div()
        .absolute()
        .left(px(bounds.left))
        .top(px(bounds.top))
        .w(px(bounds.width))
        .h(px(bounds.height))
}
