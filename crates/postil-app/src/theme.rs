//! The single place that defines colors, sizes and fonts of the UI.
//!
//! Flat graphite look: every layer is white with a low alpha over the window background.

use gpui::{App, FontWeight, Rgba, SharedString, rgba};

pub const GRID_PADDING: f32 = 12.0;
pub const GRID_GAP: f32 = 10.0;
pub const ROW_HEIGHT: f32 = 80.0;

pub const RADIUS_WINDOW: f32 = 8.0;
pub const RADIUS_CARD: f32 = 6.0;
pub const RADIUS_CONTROL: f32 = 4.0;
pub const RADIUS_CHIP: f32 = 3.0;
pub const RADIUS_BAR: f32 = 1.0;

pub const CARD_PAD_Y: f32 = 13.0;
pub const CARD_PAD_X: f32 = 14.0;
pub const LIST_GAP: f32 = 6.0;
pub const ITEM_PAD_Y: f32 = 9.0;
pub const ITEM_PAD_X: f32 = 12.0;
pub const ACCENT_BAR_WIDTH: f32 = 3.0;
pub const CARET_WIDTH: f32 = 2.0;

pub const TITLE_BAR_HEIGHT: f32 = 32.0;
pub const RESIZE_HANDLE: f32 = 14.0;
pub const BUTTON_HEIGHT: f32 = 28.0;
pub const BUTTON_PAD_X: f32 = 10.0;

pub const TEXT_SIZE: f32 = 14.0;
pub const EDITOR_TEXT_SIZE: f32 = 15.0;
pub const META_TEXT_SIZE: f32 = 11.0;
pub const SUBTITLE_TEXT_SIZE: f32 = 12.0;
pub const LABEL_TEXT_SIZE: f32 = 11.0;
pub const CARD_TITLE_SIZE: f32 = 13.0;
pub const BUTTON_TEXT_SIZE: f32 = 13.0;
pub const METRIC_TEXT_SIZE: f32 = 32.0;
pub const CODE_FONT: &str = "Noto Sans Mono";

/// Families with real bold faces as separate files. Variable fonts (Adwaita Sans, Cantarell)
/// load as a single regular face in gpui, so they never get bold.
const SANS_FAMILIES: [&str; 3] = ["Noto Sans", "DejaVu Sans", "Bitstream Vera Sans"];

/// The UI font. gpui's default (".SystemUIFont") resolves to IBM Plex Sans; when that is not
/// installed it falls back to a font looked up at regular weight, which drops every bold.
pub fn font_family(cx: &App) -> SharedString {
    let installed = cx.text_system().all_font_names();
    let found = SANS_FAMILIES
        .iter()
        .find(|family| installed.iter().any(|name| name == *family));
    SharedString::from(found.copied().unwrap_or(".SystemUIFont"))
}

pub const WEIGHT_SEMIBOLD: FontWeight = FontWeight(600.0);
pub const WEIGHT_BOLD: FontWeight = FontWeight(700.0);
pub const WEIGHT_HEADING_2: FontWeight = FontWeight(750.0);
pub const WEIGHT_EXTRA_BOLD: FontWeight = FontWeight(800.0);

/// Card and item accents. The ids are the closed palette of the extension contract.
const PALETTE: [(&str, u32); 8] = [
    ("vermelho", 0xf0606a),
    ("laranja", 0xf59e4b),
    ("amarelo", 0xf4cf52),
    ("verde", 0x4fcf8f),
    ("azul", 0x5aa6ff),
    ("roxo", 0xb18cff),
    ("rosa", 0xf479b8),
    ("cinza", 0xa0a7b4),
];

/// The color of a palette id; `None` for unknown ids.
pub fn palette_color(id: &str) -> Option<Rgba> {
    PALETTE
        .iter()
        .find(|(name, _)| *name == id)
        .map(|(_, rgb)| hex(*rgb))
}

fn hex(rgb: u32) -> Rgba {
    rgba(rgb << 8 | 0xff)
}

/// `color` with its alpha replaced by `alpha` (0.0 to 1.0).
pub fn tint(color: Rgba, alpha: f32) -> Rgba {
    Rgba { a: alpha, ..color }
}

/// Stable across runs and releases: the same card id always gets the same color.
pub fn card_accent(id: &str) -> Rgba {
    let hash = id.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    hex(PALETTE[(hash % PALETTE.len() as u64) as usize].1)
}

pub fn background() -> Rgba {
    hex(0x222226)
}

pub fn surface() -> Rgba {
    rgba(0xffffff0a)
}

pub fn hover() -> Rgba {
    rgba(0xffffff14)
}

pub fn pressed() -> Rgba {
    rgba(0xffffff1f)
}

pub fn border() -> Rgba {
    rgba(0xffffff1a)
}

pub fn hairline() -> Rgba {
    rgba(0xffffff14)
}

pub fn text() -> Rgba {
    rgba(0xffffffeb)
}

pub fn muted() -> Rgba {
    rgba(0xffffff9e)
}

pub fn faint() -> Rgba {
    rgba(0xffffff80)
}

pub fn accent() -> Rgba {
    hex(0x7aa8ff)
}

pub fn accent_fill() -> Rgba {
    tint(accent(), 0.16)
}

pub fn accent_ring() -> Rgba {
    tint(accent(), 0.5)
}

pub fn danger() -> Rgba {
    hex(0xf0606a)
}

pub fn danger_fill() -> Rgba {
    tint(danger(), 0.12)
}

pub fn danger_border() -> Rgba {
    tint(danger(), 0.45)
}

pub fn input_background() -> Rgba {
    rgba(0x00000033)
}

pub fn button() -> Rgba {
    rgba(0xffffff12)
}

pub fn button_hover() -> Rgba {
    rgba(0xffffff21)
}

pub fn chip() -> Rgba {
    hover()
}

pub fn list_row() -> Rgba {
    rgba(0xffffff09)
}

pub fn grip() -> Rgba {
    rgba(0xffffff40)
}

pub fn code_inline() -> Rgba {
    hover()
}

pub fn code_block() -> Rgba {
    rgba(0xffffff0d)
}

pub fn quote_text() -> Rgba {
    rgba(0xffffffb8)
}

pub fn quote_rule() -> Rgba {
    rgba(0xffffff33)
}

pub fn list_marker() -> Rgba {
    rgba(0xffffff8c)
}

pub fn caret() -> Rgba {
    hex(0xffffff)
}

pub const ITEM_TINT: f32 = 0.09;
pub const ITEM_TINT_HOVER: f32 = 0.16;
pub const ITEM_TINT_SELECTED: f32 = 0.24;
pub const MENU_WIDTH: f32 = 200.0;
pub const SEARCH_PREFIX: &str = "\u{2315}";
pub const CLEAR_GLYPH: &str = "\u{2715}";
pub const PIN_GLYPH: &str = "\u{2605}";
pub const CHECK_GLYPH: &str = "\u{2713}";
pub const CHECKBOX_SIZE: f32 = 16.0;

pub fn menu_background() -> Rgba {
    hex(0x2e2e33)
}

pub fn drop_line() -> Rgba {
    accent()
}
