//! Where an expanded card sits: the canvas below the topbar, minus the side panel and margins.

use crate::grid::PixelRect;
use crate::theme;

/// Bounds of the card inside the canvas area (the window below the topbar). The card keeps the
/// grid margin on every side; a visible side panel of `panel_width` px sits at its left.
pub fn expanded_bounds(viewport: (f32, f32), panel_width: f32) -> PixelRect {
    let margin = theme::GRID_PADDING;
    let top = theme::CANVAS_TOP - theme::TOPBAR_HEIGHT;
    PixelRect {
        left: margin,
        top,
        width: (viewport.0 - panel_width - 2.0 * margin).max(1.0),
        height: (viewport.1 - theme::TOPBAR_HEIGHT - top - margin).max(1.0),
    }
}
