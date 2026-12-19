//! The compact formatting toolbar above a document editor.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Styled, div,
    px,
};

use super::commands::Format;
use super::view::TextEditor;
use crate::theme;

const BUTTONS: [(&str, Format); 10] = [
    ("B", Format::Bold),
    ("I", Format::Italic),
    ("S", Format::Strike),
    ("<>", Format::Code),
    ("Link", Format::Link),
    ("\u{2022}", Format::Bullet),
    ("\u{2610}", Format::Checkbox),
    ("\u{275d}", Format::Quote),
    ("H", Format::Heading),
    ("\u{25a6}", Format::Table),
];

pub fn toolbar(cx: &mut Context<TextEditor>) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .flex_none()
        .gap(px(2.0))
        .pb(px(4.0))
        .children(BUTTONS.iter().enumerate().map(|(ix, (label, format))| {
            let format = *format;
            let weight = match format {
                Format::Bold => theme::WEIGHT_EXTRA_BOLD,
                _ => theme::WEIGHT_SEMIBOLD,
            };
            let mut button = div()
                .id(("format", ix))
                .px(px(7.0))
                .py(px(2.0))
                .rounded(px(theme::RADIUS_CONTROL))
                .text_size(px(theme::SUBTITLE_TEXT_SIZE))
                .font_weight(weight)
                .text_color(theme::muted())
                .cursor_pointer()
                .hover(|style| style.bg(theme::hover()).text_color(theme::text()))
                .child(*label);
            if format == Format::Italic {
                button = button.italic();
            }
            button.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |editor, _, window, cx| {
                    window.focus(&editor.focus, cx);
                    editor.apply_format(format, cx);
                    cx.stop_propagation();
                }),
            )
        }))
        .into_any_element()
}
