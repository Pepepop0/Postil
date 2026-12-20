//! Colors as `Rgba`: one function per token, plus the roles the card renderers use.

use gpui::{Rgba, rgba};

use super::tokens;

pub fn bg_app() -> Rgba {
    rgba(tokens::BG_APP)
}

pub fn bg_card() -> Rgba {
    rgba(tokens::BG_CARD)
}

pub fn bg_nav() -> Rgba {
    rgba(tokens::BG_NAV)
}

pub fn bg_input() -> Rgba {
    rgba(tokens::BG_INPUT)
}

pub fn bg_field() -> Rgba {
    rgba(tokens::BG_FIELD)
}

pub fn bg_popover() -> Rgba {
    rgba(tokens::BG_POPOVER)
}

pub fn backdrop() -> Rgba {
    rgba(tokens::BACKDROP)
}

pub fn state_hover() -> Rgba {
    rgba(tokens::STATE_HOVER)
}

pub fn state_selected() -> Rgba {
    rgba(tokens::STATE_SELECTED)
}

pub fn state_active() -> Rgba {
    rgba(tokens::STATE_ACTIVE)
}

pub fn border() -> Rgba {
    rgba(tokens::BORDER)
}

pub fn border_strong() -> Rgba {
    rgba(tokens::BORDER_STRONG)
}

pub fn divider() -> Rgba {
    rgba(tokens::DIVIDER)
}

pub fn text_1() -> Rgba {
    rgba(tokens::TEXT_1)
}

pub fn text_2() -> Rgba {
    rgba(tokens::TEXT_2)
}

pub fn text_3() -> Rgba {
    rgba(tokens::TEXT_3)
}

pub fn text_4() -> Rgba {
    rgba(tokens::TEXT_4)
}

pub fn accent() -> Rgba {
    rgba(tokens::ACCENT)
}

pub fn accent_on() -> Rgba {
    rgba(tokens::ACCENT_ON)
}

pub fn accent_soft() -> Rgba {
    rgba(tokens::ACCENT_SOFT)
}

pub fn accent_soft_border() -> Rgba {
    rgba(tokens::ACCENT_SOFT_BORDER)
}

pub fn ok() -> Rgba {
    rgba(tokens::OK)
}

pub fn warn() -> Rgba {
    rgba(tokens::WARN)
}

pub fn err() -> Rgba {
    rgba(tokens::ERR)
}

pub fn info() -> Rgba {
    rgba(tokens::INFO)
}

/// `color` with its alpha replaced by `alpha` (0.0 to 1.0).
pub fn tint(color: Rgba, alpha: f32) -> Rgba {
    Rgba { a: alpha, ..color }
}

pub fn background() -> Rgba {
    bg_app()
}

/// The fill of cards and panels.
pub fn surface() -> Rgba {
    bg_card()
}

pub fn hover() -> Rgba {
    state_hover()
}

pub fn hairline() -> Rgba {
    divider()
}

pub fn text() -> Rgba {
    text_1()
}

pub fn muted() -> Rgba {
    text_2()
}

pub fn faint() -> Rgba {
    text_3()
}

pub fn accent_fill() -> Rgba {
    accent_soft()
}

pub fn accent_ring() -> Rgba {
    accent_soft_border()
}

pub fn danger() -> Rgba {
    err()
}

pub fn danger_fill() -> Rgba {
    tint(err(), 0.12)
}

pub fn danger_border() -> Rgba {
    tint(err(), 0.40)
}

pub fn button() -> Rgba {
    state_selected()
}

pub fn button_hover() -> Rgba {
    state_active()
}

pub fn chip() -> Rgba {
    state_selected()
}

pub fn list_row() -> Rgba {
    bg_input()
}

pub fn grip() -> Rgba {
    text_4()
}

pub fn code_inline() -> Rgba {
    state_selected()
}

pub fn code_block() -> Rgba {
    bg_input()
}

pub fn quote_text() -> Rgba {
    text_2()
}

pub fn quote_rule() -> Rgba {
    border_strong()
}

pub fn list_marker() -> Rgba {
    text_3()
}

pub fn caret() -> Rgba {
    accent()
}

pub fn drop_line() -> Rgba {
    accent()
}
