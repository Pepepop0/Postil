//! A small popover with a label and optional key hints, shown 500 ms after hovering.

use std::time::Duration;

use gpui::{
    AppContext, Context, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::theme;

pub const TOOLTIP_DELAY: Duration = Duration::from_millis(500);

/// The tooltip view; build it through [`TooltipExt`].
pub struct Tooltip {
    text: SharedString,
    keys: Vec<SharedString>,
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(theme::SPACE_8))
            .h(px(23.0))
            .px(px(theme::SPACE_12))
            .rounded(px(theme::RADIUS_CHIP))
            .bg(theme::bg_popover())
            .border_1()
            .border_color(theme::border_strong())
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(theme::text_1())
            .child(self.text.clone())
            .children(self.keys.iter().cloned().map(key_cap))
    }
}

/// A small boxed key name, as in `Ctrl Shift P`.
pub fn key_cap(key: impl Into<SharedString>) -> impl IntoElement {
    div()
        .px(px(theme::SPACE_4))
        .h(px(17.0))
        .flex()
        .items_center()
        .rounded(px(theme::RADIUS_BADGE))
        .bg(theme::state_hover())
        .border_1()
        .border_color(theme::border())
        .text_size(px(10.5))
        .text_color(theme::text_3())
        .child(key.into())
}

/// `.tooltip` with the app look and the 500 ms delay.
pub trait TooltipExt: StatefulInteractiveElement + Sized {
    fn tooltip_text(self, text: impl Into<SharedString>) -> Self {
        self.tooltip_with_keys(text, &[])
    }

    fn tooltip_with_keys(self, text: impl Into<SharedString>, keys: &[&str]) -> Self {
        let text = text.into();
        let keys: Vec<SharedString> = keys.iter().map(|key| key.to_string().into()).collect();
        self.tooltip_show_delay(TOOLTIP_DELAY)
            .tooltip(move |_, cx| {
                let (text, keys) = (text.clone(), keys.clone());
                cx.new(|_| Tooltip { text, keys }).into()
            })
    }
}

impl<E: StatefulInteractiveElement> TooltipExt for E {}
