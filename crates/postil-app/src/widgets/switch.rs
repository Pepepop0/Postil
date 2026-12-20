//! The on/off switch: 30 by 18 px, accent when on. Toggles on click and on Space or Enter.

use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Render, Styled, Window, div, px,
};

use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchEvent {
    Toggled(bool),
}

pub struct Switch {
    on: bool,
    focus: FocusHandle,
}

impl EventEmitter<SwitchEvent> for Switch {}

impl Focusable for Switch {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Switch {
    pub fn new(on: bool, cx: &mut Context<Self>) -> Self {
        Self {
            on,
            focus: cx.focus_handle(),
        }
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Sets the state without emitting an event.
    pub fn set_on(&mut self, on: bool, cx: &mut Context<Self>) {
        self.on = on;
        cx.notify();
    }

    fn toggle(&mut self, cx: &mut Context<Self>) {
        self.on = !self.on;
        cx.emit(SwitchEvent::Toggled(self.on));
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if matches!(event.keystroke.key.as_str(), "space" | "enter") {
            self.toggle(cx);
            cx.stop_propagation();
        }
    }
}

impl Render for Switch {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let knob = theme::SWITCH_HEIGHT - 2.0 * theme::SPACE_2;
        let travel = theme::SWITCH_WIDTH - theme::SWITCH_HEIGHT;
        let focused = self.focus.is_focused(window);
        div()
            .id(("switch", cx.entity_id()))
            .track_focus(&self.focus)
            .w(px(theme::SWITCH_WIDTH))
            .h(px(theme::SWITCH_HEIGHT))
            .flex_shrink_0()
            .rounded_full()
            .border_1()
            .border_color(if focused {
                theme::accent_soft_border()
            } else {
                gpui::transparent_black().into()
            })
            .bg(if self.on {
                theme::accent()
            } else {
                theme::state_active()
            })
            .cursor_pointer()
            .on_key_down(cx.listener(|switch, event, _, cx| switch.on_key(event, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|switch, _, window, cx| {
                    window.focus(&switch.focus, cx);
                    switch.toggle(cx);
                }),
            )
            .child(
                div()
                    .absolute()
                    .top(px(theme::SPACE_2 - 1.0))
                    .left(px(theme::SPACE_2 - 1.0 + if self.on { travel } else { 0.0 }))
                    .size(px(knob))
                    .rounded_full()
                    .bg(theme::text_1()),
            )
    }
}
