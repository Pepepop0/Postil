//! A row of mutually exclusive options on a dark track; the active one is lit.

use gpui::prelude::FluentBuilder;
use gpui::{
    Context, EventEmitter, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::choice::Choice;
use crate::theme;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SegmentedEvent {
    /// The value of the newly selected option.
    Selected(SharedString),
}

pub struct Segmented {
    options: Vec<Choice>,
    selected: Option<usize>,
}

impl EventEmitter<SegmentedEvent> for Segmented {}

impl Segmented {
    pub fn new(options: Vec<Choice>, selected: Option<&str>) -> Self {
        let selected = selected.and_then(|value| position(&options, value));
        Self { options, selected }
    }

    pub fn selected_value(&self) -> Option<&SharedString> {
        self.selected.map(|ix| &self.options[ix].value)
    }

    /// Selects `value` without emitting an event; unknown values clear the selection.
    pub fn set_selected(&mut self, value: &str, cx: &mut Context<Self>) {
        self.selected = position(&self.options, value);
        cx.notify();
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.selected == Some(ix) {
            return;
        }
        self.selected = Some(ix);
        cx.emit(SegmentedEvent::Selected(self.options[ix].value.clone()));
        cx.notify();
    }
}

fn position(options: &[Choice], value: &str) -> Option<usize> {
    options.iter().position(|option| option.value == value)
}

impl Render for Segmented {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let owner = cx.entity_id().as_u64();
        let segments = self.options.iter().enumerate().map(|(ix, option)| {
            let active = self.selected == Some(ix);
            div()
                .id(SharedString::from(format!("segment-{owner}-{ix}")))
                .h_full()
                .px(px(theme::SPACE_12))
                .flex()
                .items_center()
                .rounded(px(theme::RADIUS_BADGE + 1.0))
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .cursor_pointer()
                .when(active, |segment| {
                    segment
                        .bg(theme::state_active())
                        .text_color(theme::text_1())
                        .font_weight(theme::WEIGHT_MEDIUM)
                })
                .when(!active, |segment| segment.text_color(theme::text_2()))
                .child(option.label.clone())
                .on_click(cx.listener(move |segmented, _, _, cx| segmented.select(ix, cx)))
        });
        div()
            .h(px(theme::CONTROL_HEIGHT))
            .flex()
            .items_center()
            .gap(px(theme::SPACE_2))
            .p(px(theme::SPACE_2))
            .rounded(px(theme::RADIUS_CHIP))
            .bg(theme::bg_field())
            .children(segments)
    }
}
