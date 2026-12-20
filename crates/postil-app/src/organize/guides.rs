//! The faint column and row bands of the 12-column grid.

use gpui::{AnyElement, IntoElement, Styled, div, px, rgba};

use crate::grid::{COLUMNS, Metrics};
use crate::theme;

/// White 2.5%: where a column and a row cross the two bands add up.
const BAND_ALPHA: f32 = 0.025;

/// One band per column and one per row of the first `rows` rows, positioned in the canvas.
pub fn grid_guides(metrics: &Metrics, rows: u32) -> Vec<AnyElement> {
    let band = theme::tint(rgba(0xFFFFFFFF), BAND_ALPHA);
    let column_pitch = metrics.col_width + metrics.gap;
    let row_pitch = metrics.row_height + metrics.gap;
    let height = rows as f32 * row_pitch - metrics.gap;
    let columns = (0..COLUMNS).map(|column| {
        div()
            .absolute()
            .left(px(column as f32 * column_pitch))
            .top_0()
            .w(px(metrics.col_width))
            .h(px(height))
            .bg(band)
            .into_any_element()
    });
    let lines = (0..rows).map(|row| {
        div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(row as f32 * row_pitch))
            .h(px(metrics.row_height))
            .bg(band)
            .into_any_element()
    });
    columns.chain(lines).collect()
}
