//! The single place that defines colors, sizes and fonts of the UI.

use gpui::{Rgba, rgb};

pub const GRID_PADDING: f32 = 12.0;
pub const GRID_GAP: f32 = 10.0;
pub const ROW_HEIGHT: f32 = 80.0;
pub const TITLE_BAR_HEIGHT: f32 = 28.0;
pub const RESIZE_HANDLE: f32 = 16.0;
pub const TEXT_SIZE: f32 = 14.0;
pub const SMALL_TEXT_SIZE: f32 = 12.0;
pub const METRIC_TEXT_SIZE: f32 = 32.0;
pub const CODE_FONT: &str = "monospace";

pub fn background() -> Rgba {
    rgb(0x1e1e2e)
}

pub fn card() -> Rgba {
    rgb(0x252536)
}

pub fn title_bar() -> Rgba {
    rgb(0x2f2f45)
}

pub fn border() -> Rgba {
    rgb(0x3b3b55)
}

pub fn text() -> Rgba {
    rgb(0xcdd6f4)
}

pub fn muted() -> Rgba {
    rgb(0x8d93b3)
}

pub fn accent() -> Rgba {
    rgb(0x89b4fa)
}

pub fn danger() -> Rgba {
    rgb(0xf38ba8)
}

pub fn code_background() -> Rgba {
    rgb(0x313244)
}

pub fn button() -> Rgba {
    rgb(0x3b4261)
}

pub fn button_hover() -> Rgba {
    rgb(0x4a5380)
}

pub fn input_background() -> Rgba {
    rgb(0x181825)
}

pub fn caret() -> Rgba {
    rgb(0xcdd6f4)
}
