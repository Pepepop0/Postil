//! Small uppercase section label.

use gpui::{IntoElement, ParentElement, Styled, div, px};

use crate::theme;

// WORKAROUND(gpui-letter-spacing): gpui has no letter-spacing, so the 0.06em tracking is skipped.
pub fn section_label(text: &str) -> impl IntoElement {
    div()
        .text_size(px(theme::LABEL_TEXT_SIZE))
        .font_weight(theme::WEIGHT_EXTRA_BOLD)
        .text_color(theme::faint())
        .child(text.to_uppercase())
}
