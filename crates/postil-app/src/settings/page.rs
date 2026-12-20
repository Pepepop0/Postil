//! The pieces every page is made of: title, labelled blocks of rows, rows, status and buttons.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::status::ExtStatus;
use crate::theme;

pub const PAGE_MARGIN: f32 = 56.0;
const ROW_MIN_HEIGHT: f32 = 48.0;
const ROW_PAD_X: f32 = 14.0;
const NAME_SIZE: f32 = 13.0;
const DOT_SIZE: f32 = 6.0;

/// The page title, with something (a status) next to it.
pub fn title(text: impl Into<SharedString>, beside: Option<AnyElement>) -> Div {
    div()
        .pt(px(theme::SPACE_32))
        .pb(px(theme::SPACE_8))
        .flex()
        .items_center()
        .gap(px(theme::SPACE_12))
        .child(
            div()
                .text_size(px(theme::TITLE_TEXT_SIZE))
                .font_weight(theme::WEIGHT_SEMIBOLD)
                .text_color(theme::text_1())
                .child(text.into()),
        )
        .children(beside)
}

/// A paragraph under the title or between blocks.
pub fn note(text: impl Into<SharedString>, color: gpui::Rgba) -> Div {
    div()
        .py(px(theme::SPACE_8))
        .text_size(px(theme::META_TEXT_SIZE))
        .text_color(color)
        .child(text.into())
}

/// A labelled block: the label above, the rows inside a bordered surface.
pub fn section(label: impl Into<SharedString>, rows: Vec<AnyElement>) -> Div {
    let last = rows.len().saturating_sub(1);
    let rows = rows.into_iter().enumerate().map(|(ix, row)| {
        div()
            .when(ix > 0, |r| r.border_t_1().border_color(theme::divider()))
            .when(ix == last, |r| r.rounded_b(px(theme::RADIUS_MENU)))
            .child(row)
    });
    div()
        .pt(px(theme::SPACE_20))
        .flex()
        .flex_col()
        .gap(px(theme::SPACE_8))
        .child(
            div()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .font_weight(theme::WEIGHT_SEMIBOLD)
                .text_color(theme::text_2())
                .child(label.into()),
        )
        .child(
            div()
                .rounded(px(theme::RADIUS_MENU))
                .border_1()
                .border_color(theme::border())
                .bg(theme::bg_input())
                .children(rows),
        )
}

/// What one row shows on its left; the control goes on its right.
pub struct RowText {
    pub label: SharedString,
    pub description: SharedString,
    /// A problem with the value, under the description.
    pub error: Option<SharedString>,
    /// An answer (an action's result), under the description.
    pub result: Option<SharedString>,
}

impl RowText {
    pub fn new(label: impl Into<SharedString>, description: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: description.into(),
            error: None,
            result: None,
        }
    }
}

pub fn row(text: RowText, control: impl IntoElement) -> Div {
    row_frame(None, text, control)
}

/// A row that starts with an icon, as in the extension list.
pub fn row_with_icon(lead: impl IntoElement, text: RowText, control: impl IntoElement) -> Div {
    row_frame(Some(lead.into_any_element()), text, control)
}

fn row_frame(lead: Option<AnyElement>, text: RowText, control: impl IntoElement) -> Div {
    div()
        .min_h(px(ROW_MIN_HEIGHT))
        .px(px(ROW_PAD_X))
        .py(px(theme::SPACE_8))
        .flex()
        .items_center()
        .gap(px(theme::SPACE_12))
        .children(lead)
        .child(row_text(text))
        .child(div().flex_shrink_0().child(control))
}

fn row_text(text: RowText) -> Div {
    let line = |text: SharedString, color| {
        div()
            .text_size(px(theme::META_TEXT_SIZE))
            .text_color(color)
            .child(text)
    };
    div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .gap(px(theme::SPACE_2))
        .child(
            div()
                .text_size(px(NAME_SIZE))
                .font_weight(theme::WEIGHT_MEDIUM)
                .text_color(theme::text_1())
                .child(text.label),
        )
        .when(!text.description.is_empty(), |t| {
            t.child(line(text.description, theme::text_3()))
        })
        .children(text.error.map(|error| line(error, theme::err())))
        .children(text.result.map(|result| line(result, theme::text_2())))
}

/// A dot and the status word, as in the extension list.
pub fn status(status: &ExtStatus) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(theme::SPACE_6))
        .child(
            div()
                .size(px(DOT_SIZE))
                .rounded_full()
                .bg(status.kind.color()),
        )
        .child(
            div()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(theme::text_2())
                .child(status.kind.label()),
        )
}

/// The bordered button of the settings blocks.
pub fn outline_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .h(px(theme::CONTROL_HEIGHT))
        .px(px(theme::SPACE_12))
        .flex()
        .items_center()
        .rounded(px(theme::RADIUS_CHIP))
        .border_1()
        .border_color(theme::border_strong())
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(theme::text_1())
        .cursor_pointer()
        .hover(|style| style.bg(theme::state_hover()))
        .on_click(on_click)
        .child(label.into())
}
