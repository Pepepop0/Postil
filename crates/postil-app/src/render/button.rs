//! Plain text button shared by cards and forms.

use gpui::{
    App, ClickEvent, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::theme;

pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(theme::BUTTON_HEIGHT))
        .px(px(theme::BUTTON_PAD_X))
        .flex()
        .items_center()
        .rounded(px(theme::RADIUS_CONTROL))
        .bg(theme::button())
        .text_size(px(theme::BUTTON_TEXT_SIZE))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(theme::text())
        .cursor_pointer()
        .hover(|style| style.bg(theme::button_hover()))
        .on_click(on_click)
        .child(label.into())
}
