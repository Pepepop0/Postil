//! A button that opens a menu of choices below it; keyboard driven when focused.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, EventEmitter, FocusHandle, Focusable,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Render, SharedString, StatefulInteractiveElement, Styled, Window, anchored, canvas,
    deferred, div, point, px,
};

use super::choice::Choice;
use super::menu_index::{Step, step, step_for_key};
use crate::icons::{Icon, icon};
use crate::theme;

/// Above the dialog that may contain the dropdown.
const MENU_PRIORITY: usize = 2;
const MENU_GAP: f32 = 4.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropdownEvent {
    /// The value of the chosen option.
    Selected(SharedString),
}

pub struct Dropdown {
    options: Vec<Choice>,
    selected: Option<usize>,
    /// Shown on the button while nothing is selected.
    placeholder: SharedString,
    open: bool,
    highlighted: usize,
    focus: FocusHandle,
    /// Where the button was painted last; the menu opens against it.
    button_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl EventEmitter<DropdownEvent> for Dropdown {}

impl Focusable for Dropdown {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Dropdown {
    pub fn new(
        options: Vec<Choice>,
        selected: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        cx.on_focus_out(&focus, window, |dropdown, _, _, cx| dropdown.close(cx))
            .detach();
        let selected = selected.and_then(|value| options.iter().position(|o| o.value == value));
        Self {
            options,
            selected,
            placeholder: SharedString::default(),
            open: false,
            highlighted: 0,
            focus,
            button_bounds: Rc::default(),
        }
    }

    /// The button label while no option is selected (for pickers that never keep a selection).
    pub fn with_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    pub fn selected_value(&self) -> Option<&SharedString> {
        self.selected.map(|ix| &self.options[ix].value)
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Selects `value` without emitting an event; unknown values clear the selection.
    pub fn set_selected(&mut self, value: &str, cx: &mut Context<Self>) {
        self.selected = self.options.iter().position(|option| option.value == value);
        cx.notify();
    }

    fn open_menu(&mut self, cx: &mut Context<Self>) {
        self.highlighted = self.selected.unwrap_or(0);
        self.open = true;
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if !self.open {
            return;
        }
        self.open = false;
        cx.notify();
    }

    fn choose(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.open = false;
        if self.selected != Some(ix) {
            self.selected = Some(ix);
            cx.emit(DropdownEvent::Selected(self.options[ix].value.clone()));
        }
        cx.notify();
    }

    fn move_highlight(&mut self, by: Step, cx: &mut Context<Self>) {
        self.highlighted = step(self.highlighted, self.options.len(), by);
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if !self.open {
            if matches!(key, "down" | "up" | "enter" | "space") {
                self.open_menu(cx);
                cx.stop_propagation();
            }
            return;
        }
        match (key, step_for_key(key)) {
            ("enter" | "space", _) => self.choose(self.highlighted, cx),
            ("escape" | "tab", _) => self.close(cx),
            (_, Some(by)) => self.move_highlight(by, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn press_button(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        match self.open {
            true => self.close(cx),
            false => self.open_menu(cx),
        }
    }

    fn press_outside(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        // A press on the button toggles the menu itself.
        if !self.button_bounds.get().contains(&event.position) {
            self.close(cx);
        }
    }

    fn button_label(&self) -> SharedString {
        let label = self.selected.map(|ix| self.options[ix].label.clone());
        label.unwrap_or_else(|| self.placeholder.clone())
    }

    fn menu(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.button_bounds.get();
        let rows: Vec<_> = (self.options.iter().enumerate())
            .map(|(ix, option)| self.menu_row(ix, option, cx))
            .collect();
        let menu = div()
            .id(("dropdown-menu", cx.entity_id()))
            .occlude()
            .min_w(bounds.size.width)
            .p(px(theme::SPACE_4))
            .flex()
            .flex_col()
            .rounded(px(theme::RADIUS_MENU))
            .bg(theme::bg_popover())
            .border_1()
            .border_color(theme::border_strong())
            .on_mouse_down_out(
                cx.listener(|dropdown, event, _, cx| dropdown.press_outside(event, cx)),
            )
            .children(rows);
        deferred(
            anchored()
                .anchor(Anchor::TopLeft)
                .attach(bounds, Anchor::BottomLeft)
                .offset(point(px(0.0), px(MENU_GAP)))
                .snap_to_window()
                .child(menu),
        )
        .with_priority(MENU_PRIORITY)
    }

    fn menu_row(&self, ix: usize, option: &Choice, cx: &mut Context<Self>) -> AnyElement {
        let highlighted = ix == self.highlighted;
        let owner = cx.entity_id().as_u64();
        div()
            .id(SharedString::from(format!("dropdown-option-{owner}-{ix}")))
            .h(px(theme::MENU_ROW_HEIGHT))
            .px(px(theme::SPACE_8))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(theme::SPACE_12))
            .rounded(px(theme::RADIUS_BADGE + 1.0))
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(theme::text_1())
            .cursor_pointer()
            .bg(if highlighted {
                theme::state_selected()
            } else {
                gpui::transparent_black().into()
            })
            .child(option.label.clone())
            .children(
                (self.selected == Some(ix))
                    .then(|| icon(Icon::Check, theme::ICON_SIZE_SMALL, theme::accent())),
            )
            .on_click(cx.listener(move |dropdown, _, _, cx| dropdown.choose(ix, cx)))
            .into_any_element()
    }
}

impl Render for Dropdown {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.is_focused(window);
        let measured = self.button_bounds.clone();
        let button = div()
            .id(("dropdown", cx.entity_id()))
            .track_focus(&self.focus)
            .relative()
            .h(px(theme::CONTROL_HEIGHT))
            .px(px(theme::SPACE_8))
            .flex()
            .items_center()
            .gap(px(theme::SPACE_8))
            .rounded(px(theme::RADIUS_CHIP))
            .bg(theme::state_selected())
            .border_1()
            .border_color(if focused {
                theme::accent_soft_border()
            } else {
                gpui::transparent_black().into()
            })
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(theme::text_1())
            .cursor_pointer()
            .on_key_down(cx.listener(|dropdown, event, _, cx| dropdown.on_key(event, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|dropdown, _, window, cx| dropdown.press_button(window, cx)),
            )
            .child(
                canvas(move |bounds, _, _| measured.set(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .child(div().flex_1().truncate().child(self.button_label()))
            .child(icon(
                Icon::ChevronDown,
                theme::ICON_SIZE_SMALL,
                theme::text_2(),
            ));
        div()
            .child(button)
            .children(self.open.then(|| self.menu(cx)))
    }
}
