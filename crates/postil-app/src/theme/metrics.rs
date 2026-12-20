//! Radii, spacing, type sizes and the fixed sizes of the layout.

use gpui::FontWeight;

pub const RADIUS_BAR: f32 = 1.0;
/// Badges and keys.
pub const RADIUS_BADGE: f32 = 5.0;
/// Chips, icon buttons and the controls of the settings blocks.
pub const RADIUS_CHIP: f32 = 7.0;
/// Inputs, buttons and rows.
pub const RADIUS_CONTROL: f32 = 8.0;
/// Menus, toasts and blocks of rows.
pub const RADIUS_MENU: f32 = 10.0;
pub const RADIUS_CARD: f32 = 12.0;
/// The command palette and the dialogs.
pub const RADIUS_DIALOG: f32 = 14.0;

pub const SPACE_2: f32 = 2.0;
pub const SPACE_4: f32 = 4.0;
pub const SPACE_6: f32 = 6.0;
pub const SPACE_8: f32 = 8.0;
pub const SPACE_12: f32 = 12.0;
pub const SPACE_16: f32 = 16.0;
pub const SPACE_20: f32 = 20.0;
pub const SPACE_24: f32 = 24.0;
pub const SPACE_32: f32 = 32.0;

pub const TOPBAR_HEIGHT: f32 = 34.0;
/// Distance from the window top to the first row of the canvas.
pub const CANVAS_TOP: f32 = 46.0;
pub const GRID_PADDING: f32 = 18.0;
pub const GRID_GAP: f32 = 12.0;
pub const ROW_HEIGHT: f32 = 65.0;

pub const CARD_HEADER_HEIGHT: f32 = 40.0;
pub const CARD_HEADER_PAD_X: f32 = 14.0;
pub const CARD_PAD_Y: f32 = 12.0;
pub const CARD_PAD_X: f32 = 12.0;
pub const LIST_GAP: f32 = 6.0;
pub const ITEM_PAD_X: f32 = 12.0;
pub const ACCENT_BAR_WIDTH: f32 = 3.0;
pub const CARET_WIDTH: f32 = 2.0;

pub const RESIZE_HANDLE: f32 = 14.0;
pub const BUTTON_HEIGHT: f32 = 28.0;
pub const BUTTON_PAD_X: f32 = 10.0;
pub const CONTROL_HEIGHT: f32 = 26.0;
pub const INPUT_HEIGHT: f32 = 32.0;
pub const CHIP_HEIGHT: f32 = 24.0;

pub const ICON_SIZE: f32 = 16.0;
pub const ICON_SIZE_TOPBAR: f32 = 14.0;
pub const ICON_SIZE_SMALL: f32 = 12.0;

pub const SWITCH_WIDTH: f32 = 30.0;
pub const SWITCH_HEIGHT: f32 = 18.0;

pub const MENU_WIDTH: f32 = 200.0;
pub const MENU_ROW_HEIGHT: f32 = 28.0;
pub const CHECKBOX_SIZE: f32 = 16.0;

pub const ITEM_TINT: f32 = 0.09;
pub const ITEM_TINT_HOVER: f32 = 0.16;
pub const ITEM_TINT_SELECTED: f32 = 0.24;

pub const DISPLAY_TEXT_SIZE: f32 = 34.0;
pub const TITLE_LARGE_TEXT_SIZE: f32 = 26.0;
pub const TITLE_TEXT_SIZE: f32 = 20.0;
pub const SUBTITLE_LARGE_TEXT_SIZE: f32 = 18.0;
pub const TEXT_SIZE: f32 = 13.0;
pub const EDITOR_TEXT_SIZE: f32 = 14.0;
pub const SMALL_TEXT_SIZE: f32 = 12.0;
pub const META_TEXT_SIZE: f32 = 11.0;
pub const MONO_TEXT_SIZE: f32 = 12.0;
pub const SUBTITLE_TEXT_SIZE: f32 = SMALL_TEXT_SIZE;
pub const LABEL_TEXT_SIZE: f32 = META_TEXT_SIZE;
pub const CARD_TITLE_SIZE: f32 = TEXT_SIZE;
pub const BUTTON_TEXT_SIZE: f32 = SMALL_TEXT_SIZE;
pub const METRIC_TEXT_SIZE: f32 = TITLE_LARGE_TEXT_SIZE;
pub const CODE_FONT: &str = "Noto Sans Mono";

pub const WEIGHT_MEDIUM: FontWeight = FontWeight(500.0);
pub const WEIGHT_SEMIBOLD: FontWeight = FontWeight(600.0);
pub const WEIGHT_BOLD: FontWeight = FontWeight(700.0);
pub const WEIGHT_HEADING_2: FontWeight = FontWeight(750.0);
pub const WEIGHT_EXTRA_BOLD: FontWeight = FontWeight(800.0);

pub const CHECK_GLYPH: &str = "\u{2713}";
pub const SEARCH_PREFIX: &str = "\u{2315}";
pub const CLEAR_GLYPH: &str = "\u{2715}";
pub const PIN_GLYPH: &str = "\u{2605}";
