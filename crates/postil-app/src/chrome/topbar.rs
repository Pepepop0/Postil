//! The top row: no background and no border, an empty left corner, the path of the expanded
//! card in the middle (which is also the drag area) and the icons and window controls on the right.

use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::{
    Action, App, ClickEvent, Context, Div, EventEmitter, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement, Render, Rgba,
    SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::window_actions::WindowActions;
use crate::actions::{OpenPalette, OpenSettings};
use crate::icons::{Icon, icon};
use crate::theme;
use crate::widgets::TooltipExt;

const BUTTON_SIZE: f32 = 24.0;
const BUTTON_RADIUS: f32 = 6.0;
const CONTROL_ICON_SIZE: f32 = 13.0;
/// Gap between the icon group and the window controls.
const GROUP_GAP: f32 = 16.0;
const RIGHT_MARGIN: f32 = 8.0;
const SEARCH_HINT: &str = "Pesquisar e executar";
const BELL_HINT: &str = "Notificações (em breve)";
const PANEL_HINT: &str = "Mostrar ou ocultar painel";
/// Distance of the panel toggle from the left edge.
const PANEL_TOGGLE_LEFT: f32 = 12.0;

/// What the topbar asks of its owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopbarEvent {
    TogglePanel,
    /// The close button was pressed; the owner flushes what it holds and closes the window.
    Close,
}

impl EventEmitter<TopbarEvent> for Topbar {}

pub struct Topbar {
    actions: Rc<dyn WindowActions>,
    path: Option<SharedString>,
    /// `Some(open)` while the expanded card has a side panel: the toggle button is shown.
    panel: Option<bool>,
    /// Set by a press in the drag area; the first pointer move while it is set starts the move.
    press_to_move: bool,
}

impl Topbar {
    pub fn new(actions: Rc<dyn WindowActions>) -> Self {
        Self {
            actions,
            path: None,
            panel: None,
            press_to_move: false,
        }
    }

    pub fn path(&self) -> Option<&SharedString> {
        self.path.as_ref()
    }

    /// Shows the panel toggle at the left edge (`Some(open)`) or hides it (`None`).
    pub fn set_panel_toggle(&mut self, panel: Option<bool>, cx: &mut Context<Self>) {
        if self.panel == panel {
            return;
        }
        self.panel = panel;
        cx.notify();
    }

    pub fn panel_toggle(&self) -> Option<bool> {
        self.panel
    }

    fn panel_toggle_button(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let open = self.panel?;
        let color = if open {
            theme::text_1()
        } else {
            theme::text_2()
        };
        Some(
            div()
                .flex()
                .flex_shrink_0()
                .child(div().w(px(PANEL_TOGGLE_LEFT)).flex_shrink_0())
                .child(
                    button("topbar-panel", Icon::Panel, theme::ICON_SIZE_TOPBAR, color)
                        .when(open, |toggle| toggle.bg(theme::state_selected()))
                        .tooltip_text(PANEL_HINT)
                        .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                            cx.emit(TopbarEvent::TogglePanel)
                        })),
                ),
        )
    }

    pub fn set_actions(&mut self, actions: Rc<dyn WindowActions>, cx: &mut Context<Self>) {
        self.actions = actions;
        cx.notify();
    }

    /// The text shown in the middle; `None` while no card is expanded.
    pub fn set_path(&mut self, path: Option<SharedString>, cx: &mut Context<Self>) {
        self.path = path;
        cx.notify();
    }

    fn press_drag_area(&mut self, event: &MouseDownEvent, window: &mut Window) {
        if event.click_count >= 2 {
            self.press_to_move = false;
            self.actions.toggle_maximize(window);
            return;
        }
        self.press_to_move = true;
    }

    fn move_in_drag_area(&mut self, event: &MouseMoveEvent, window: &mut Window) {
        if !self.press_to_move || !event.dragging() {
            return;
        }
        self.press_to_move = false;
        self.actions.start_move(window);
    }

    fn release_drag_area(&mut self, _: &MouseUpEvent) {
        self.press_to_move = false;
    }

    fn drag_area(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("topbar-drag")
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .text_color(theme::text_2())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|bar, event, window, _| bar.press_drag_area(event, window)),
            )
            .on_mouse_move(
                cx.listener(|bar, event, window, _| bar.move_in_drag_area(event, window)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|bar, event, _, _| bar.release_drag_area(event)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|bar, event, _, _| bar.release_drag_area(event)),
            )
            .children(self.path.clone())
    }

    fn icon_group(&self) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .gap(px(theme::SPACE_2))
            .child(
                dispatching("topbar-search", Icon::Search, OpenPalette)
                    .tooltip_with_keys(SEARCH_HINT, &["/", "Ctrl Shift P"]),
            )
            .child(dispatching("topbar-settings", Icon::Settings, OpenSettings))
            .child(
                // Inert until notifications exist.
                button(
                    "topbar-bell",
                    Icon::Bell,
                    theme::ICON_SIZE_TOPBAR,
                    theme::text_2(),
                )
                .tooltip_text(BELL_HINT),
            )
    }

    fn window_controls(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let maximize = if window.is_maximized() {
            Icon::Restore
        } else {
            Icon::Maximize
        };
        let (minimize_with, toggle_with) = (self.actions.clone(), self.actions.clone());
        div()
            .flex()
            .items_center()
            .child(
                control("window-minimize", Icon::Minimize)
                    .on_click(move |_: &ClickEvent, window, _| minimize_with.minimize(window)),
            )
            .child(
                control("window-maximize", maximize)
                    .on_click(move |_: &ClickEvent, window, _| toggle_with.toggle_maximize(window)),
            )
            .child(
                control("window-close", Icon::Close)
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(TopbarEvent::Close))),
            )
    }
}

impl Render for Topbar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("topbar")
            .h(px(theme::TOPBAR_HEIGHT))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .children(self.panel_toggle_button(cx))
            .child(self.drag_area(cx))
            .child(self.icon_group())
            .child(div().w(px(GROUP_GAP)).flex_shrink_0())
            .child(self.window_controls(window, cx))
            .child(div().w(px(RIGHT_MARGIN)).flex_shrink_0())
    }
}

/// A 24 px square with a centered icon and a hover fill.
fn button(id: &'static str, glyph: Icon, size: f32, color: Rgba) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(BUTTON_SIZE))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(BUTTON_RADIUS))
        .text_color(color)
        .cursor_pointer()
        .hover(|style| style.bg(theme::state_hover()))
        .child(icon(glyph, size, color))
}

/// An icon button that dispatches `action` along the focus path.
fn dispatching(id: &'static str, glyph: Icon, action: impl Action + Clone) -> Stateful<Div> {
    button(id, glyph, theme::ICON_SIZE_TOPBAR, theme::text_2()).on_click(
        move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
            window.dispatch_action(action.boxed_clone(), cx);
        },
    )
}

fn control(id: &'static str, glyph: Icon) -> Stateful<Div> {
    button(id, glyph, CONTROL_ICON_SIZE, theme::text_3())
}
