//! The color tokens of the mockup README, as `0xRRGGBBAA` constants.
//!
//! Alpha bytes are the README percentages rounded to the nearest byte.

pub const BG_APP: u32 = 0x0A0A0CFF;
pub const BG_CARD: u32 = 0x121215FF;
pub const BG_NAV: u32 = 0x0E0E11FF;
/// White 3%.
pub const BG_INPUT: u32 = 0xFFFFFF08;
/// Black 28%.
pub const BG_FIELD: u32 = 0x00000047;
pub const BG_POPOVER: u32 = 0x1B1B20FF;
/// `rgba(4,4,6,0.62)`.
pub const BACKDROP: u32 = 0x0404069E;

/// White 4%.
pub const STATE_HOVER: u32 = 0xFFFFFF0A;
/// White 7%.
pub const STATE_SELECTED: u32 = 0xFFFFFF12;
/// White 10%.
pub const STATE_ACTIVE: u32 = 0xFFFFFF1A;

/// White 8%.
pub const BORDER: u32 = 0xFFFFFF14;
/// White 14%.
pub const BORDER_STRONG: u32 = 0xFFFFFF24;
/// White 5%.
pub const DIVIDER: u32 = 0xFFFFFF0D;

pub const TEXT_1: u32 = 0xEDEDF0FF;
pub const TEXT_2: u32 = 0xA9A9B2FF;
pub const TEXT_3: u32 = 0x7C7C87FF;
pub const TEXT_4: u32 = 0x55555FFF;

pub const ACCENT: u32 = 0xF59A52FF;
pub const ACCENT_ON: u32 = 0x1B1008FF;
/// Accent 12% (the README gives 10 to 16%).
pub const ACCENT_SOFT: u32 = 0xF59A521F;
/// Accent 40% (the README gives 30 to 45%).
pub const ACCENT_SOFT_BORDER: u32 = 0xF59A5266;

pub const OK: u32 = 0x5BC98CFF;
pub const WARN: u32 = 0xE9C046FF;
pub const ERR: u32 = 0xF0616DFF;
pub const INFO: u32 = 0x5B9DF5FF;

/// The closed palette of the extension contract, `(id, 0xRRGGBB)`.
pub const PALETTE: [(&str, u32); 8] = [
    ("vermelho", 0xF0616D),
    ("laranja", 0xF08A4B),
    ("amarelo", 0xE9C046),
    ("verde", 0x5BC98C),
    ("azul", 0x5B9DF5),
    ("roxo", 0xA48BF7),
    ("rosa", 0xEE7FB8),
    ("cinza", 0x8C8C98),
];
