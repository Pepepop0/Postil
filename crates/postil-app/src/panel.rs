//! The expanded card's extras drawn by the Core: the side panel tree and the two columns.

mod canvas;
mod columns;
mod rows;
mod view;

pub use canvas::expanded_bounds;
pub use columns::{BodyColumns, column_widths};
pub use rows::{INDENT, PANEL_WIDTH, PanelRow, panel_rows};
