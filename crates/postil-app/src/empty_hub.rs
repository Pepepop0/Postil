//! The start guide shown while the canvas has no card (mockup `09`).

use gpui::{
    App, ClickEvent, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, Window, div, px,
};

use crate::icons::{Icon, icon};
use crate::theme;
use crate::widgets::key_cap;

pub const TITLE: &str = "Seu hub começa vazio";
pub const OPEN_SETTINGS_LABEL: &str = "Abrir Configurações";
const INTRO: &str = "O Postil só mostra cards, e cada card vem de uma extensão.";
const SETTINGS_PATH: &str = "Configurações › Extensões";
const BUTTON_HEIGHT: f32 = 36.0;
const TILE_SIZE: f32 = 51.0;

/// The guide, centered in the free area under the topbar. `open_settings` runs when the
/// primary button is pressed.
pub fn start_guide(
    open_settings: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .absolute()
        .top(px(theme::TOPBAR_HEIGHT))
        .left_0()
        .right_0()
        .bottom_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(tile())
        .child(
            div()
                .mt(px(theme::SPACE_24))
                .text_size(px(21.0))
                .font_weight(theme::WEIGHT_SEMIBOLD)
                .child(TITLE),
        )
        .child(paragraph())
        .child(primary_button(open_settings))
        .child(shortcut_hint())
}

fn tile() -> impl IntoElement {
    div()
        .size(px(TILE_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(14.0))
        .bg(theme::state_selected())
        .border_1()
        .border_color(theme::border_strong())
        .child(icon(Icon::Puzzle, 22.0, theme::text_1()))
}

fn paragraph() -> impl IntoElement {
    div()
        .mt(px(theme::SPACE_8))
        .max_w(px(460.0))
        .text_size(px(13.5))
        .text_color(theme::text_2())
        .text_center()
        .child(format!(
            "{INTRO} Ative as que quiser em {SETTINGS_PATH} e os cards aparecem aqui."
        ))
}

fn primary_button(
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id("start-open-settings")
        .mt(px(theme::SPACE_24))
        .h(px(BUTTON_HEIGHT))
        .px(px(theme::SPACE_16))
        .flex()
        .items_center()
        .gap(px(theme::SPACE_8))
        .rounded(px(9.0))
        .bg(theme::accent())
        .text_size(px(theme::TEXT_SIZE))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(theme::accent_on())
        .cursor_pointer()
        .on_click(on_click)
        .child(icon(Icon::Settings, 14.0, theme::accent_on()))
        .child(OPEN_SETTINGS_LABEL)
}

fn shortcut_hint() -> impl IntoElement {
    div()
        .mt(px(theme::SPACE_20))
        .flex()
        .items_center()
        .gap(px(theme::SPACE_6))
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(theme::text_3())
        .child("ou pressione")
        .child(key_cap("Ctrl Shift P"))
        .child("ou")
        .child(key_cap("/"))
        .child("para pesquisar e executar")
}
