//! A modal dialog: dimmed backdrop, centered panel. Escape and a click outside close it, and the
//! focus goes back to where it was.

use gpui::{
    AnyView, App, Context, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, Pixels, Render, Styled, Window, deferred, div, px,
};

use crate::theme;

/// Above the content, below the menus that dropdowns open inside a dialog.
const PRIORITY: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogClosed;

pub struct Dialog {
    content: AnyView,
    width: Pixels,
    height: Pixels,
    focus: FocusHandle,
    previous: Option<FocusHandle>,
    closed: bool,
}

impl EventEmitter<DialogClosed> for Dialog {}

impl Focusable for Dialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Dialog {
    /// Opens the dialog: remembers the focused element and takes the focus.
    pub fn new(
        content: impl Into<AnyView>,
        (width, height): (f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let previous = window.focused(cx);
        window.focus(&focus, cx);
        Self {
            content: content.into(),
            width: px(width),
            height: px(height),
            focus,
            previous,
            closed: false,
        }
    }

    /// Closes the dialog and gives the focus back; the owner drops the entity on the event.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Some(previous) = self.previous.take() {
            // After the press that closed the dialog: gpui focuses the backdrop on mouse down.
            window.defer(cx, move |window, cx| window.focus(&previous, cx));
        }
        cx.emit(DialogClosed);
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            self.close(window, cx);
            cx.stop_propagation();
        }
    }
}

impl Render for Dialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div()
            .id("dialog-panel")
            .occlude()
            .w(self.width)
            .h(self.height)
            .max_w_full()
            .max_h_full()
            .overflow_hidden()
            .rounded(px(theme::RADIUS_DIALOG))
            .border_1()
            .border_color(theme::border_strong())
            .bg(theme::bg_card())
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.content.clone());
        deferred(
            div()
                .id("dialog-backdrop")
                .key_context("Dialog")
                .track_focus(&self.focus)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme::backdrop())
                .on_key_down(
                    cx.listener(|dialog, event, window, cx| dialog.on_key(event, window, cx)),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|dialog, _, window, cx| dialog.close(window, cx)),
                )
                .child(panel),
        )
        .with_priority(PRIORITY)
    }
}
