//! The invisible zones along the window border that start an interactive resize.

use std::rc::Rc;

use gpui::{AnyElement, InteractiveElement, IntoElement, MouseButton, ResizeEdge, Styled, div, px};

use super::window_actions::WindowActions;

/// Width of the side zones.
pub const EDGE_SIZE: f32 = 6.0;
/// Side of the square corner zones; the side zones stop where a corner starts.
const CORNER_SIZE: f32 = 12.0;

/// The eight zones. Draw them last so they sit above the content.
pub fn edge_zones(actions: &Rc<dyn WindowActions>) -> Vec<AnyElement> {
    use ResizeEdge::*;
    [
        Top,
        Bottom,
        Left,
        Right,
        TopLeft,
        TopRight,
        BottomLeft,
        BottomRight,
    ]
    .into_iter()
    .map(|edge| zone(edge, actions.clone()))
    .collect()
}

fn zone(edge: ResizeEdge, actions: Rc<dyn WindowActions>) -> AnyElement {
    let layout = div().absolute();
    let layout = place(layout, edge);
    with_cursor(layout, edge)
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            actions.start_resize(window, edge);
            cx.stop_propagation();
        })
        .into_any_element()
}

fn place(zone: gpui::Div, edge: ResizeEdge) -> gpui::Div {
    let (side, corner) = (px(EDGE_SIZE), px(CORNER_SIZE));
    match edge {
        ResizeEdge::Top => zone.top_0().left(corner).right(corner).h(side),
        ResizeEdge::Bottom => zone.bottom_0().left(corner).right(corner).h(side),
        ResizeEdge::Left => zone.left_0().top(corner).bottom(corner).w(side),
        ResizeEdge::Right => zone.right_0().top(corner).bottom(corner).w(side),
        ResizeEdge::TopLeft => zone.top_0().left_0().size(corner),
        ResizeEdge::TopRight => zone.top_0().right_0().size(corner),
        ResizeEdge::BottomLeft => zone.bottom_0().left_0().size(corner),
        ResizeEdge::BottomRight => zone.bottom_0().right_0().size(corner),
    }
}

fn with_cursor(zone: gpui::Div, edge: ResizeEdge) -> gpui::Div {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => zone.cursor_ns_resize(),
        ResizeEdge::Left | ResizeEdge::Right => zone.cursor_ew_resize(),
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => zone.cursor_nwse_resize(),
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => zone.cursor_nesw_resize(),
    }
}
