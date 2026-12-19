//! Keeps keyboard focus inside a card when an update destroys the widget that held it.

use gpui::{App, Context, Focusable, Window};

use super::card::CardState;
use super::hub::Hub;

/// Whether the card (or a widget inside it) holds the window focus.
pub fn holds_focus(card: &CardState, window: &Window, cx: &App) -> bool {
    card.focus
        .as_ref()
        .is_some_and(|focus| focus.contains_focused(window, cx))
}

/// After an update: when the card held focus before it and no surviving widget holds it now,
/// the focused widget was removed, so the card itself takes focus and its shortcuts keep working.
pub fn restore_after_update(
    card: &CardState,
    had_focus: bool,
    window: &mut Window,
    cx: &mut Context<Hub>,
) {
    let Some(focus) = &card.focus else {
        return;
    };
    if !had_focus || focus.is_focused(window) || widget_focused(card, window, cx) {
        return;
    }
    window.focus(focus, cx);
}

fn widget_focused(card: &CardState, window: &Window, cx: &App) -> bool {
    let widgets = &card.widgets;
    let inputs = widgets.inputs.values().map(|state| &state.editor);
    let editors = widgets
        .documents
        .values()
        .chain(widgets.fields.values())
        .chain(inputs);
    editors
        .into_iter()
        .any(|editor| editor.focus_handle(cx).is_focused(window))
}
