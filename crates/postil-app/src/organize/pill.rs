//! The floating pill that says organize mode is on and leaves it.

use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use crate::icons::{Icon, icon};
use crate::theme;
use crate::widgets::key_cap;

const WIDTH: f32 = 344.0;
const HEIGHT: f32 = 40.0;
const BOTTOM_MARGIN: f32 = 24.0;
const DONE_WIDTH: f32 = 76.0;
const DONE_HEIGHT: f32 = 28.0;
const DONE_LABEL: &str = "Concluir";

/// Centered above the bottom edge of the window; `on_done` runs when the button is pressed.
pub fn pill(on_done: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(BOTTOM_MARGIN))
        .flex()
        .justify_center()
        .child(
            div()
                .id("organize-pill")
                .occlude()
                .w(px(WIDTH))
                .h(px(HEIGHT))
                .pl(px(theme::SPACE_16))
                .pr(px(6.0))
                .flex()
                .items_center()
                .gap(px(theme::SPACE_8))
                .rounded_full()
                .bg(theme::bg_popover())
                .border_1()
                .border_color(theme::border_strong())
                .text_size(px(12.5))
                .child(icon(Icon::Layout, 14.0).text_color(theme::accent()))
                .child(
                    div()
                        .font_weight(theme::WEIGHT_MEDIUM)
                        .child("Organizar canvas"),
                )
                .child(div().w(px(1.0)).h(px(16.0)).bg(theme::border_strong()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(theme::SPACE_6))
                        .text_size(px(11.5))
                        .text_color(theme::text_3())
                        .child(key_cap("Esc"))
                        .child("para sair"),
                )
                .child(done_button(on_done)),
        )
}

fn done_button(
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id("organize-done")
        .ml_auto()
        .w(px(DONE_WIDTH))
        .h(px(DONE_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(theme::accent())
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(theme::accent_on())
        .cursor_pointer()
        .on_click(on_click)
        .child(DONE_LABEL)
}
