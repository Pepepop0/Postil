//! Builds the card for the current screen.

mod common;
mod detail;
mod item;
mod list;

use postil_sdk::Card;

use crate::app::{App, Detail, Screen};
use crate::ids;
use common::button;

pub fn build(app: &App) -> Card {
    match &app.screen {
        Screen::List => list::card(app),
        Screen::Detail(detail) if app.expanded => columns(app, detail),
        Screen::Detail(detail) => detail::card(app, detail),
    }
}

/// The expanded card: the list on the left, the open task on the right.
fn columns(app: &App, detail: &Detail) -> Card {
    let side = detail::card(app, detail);
    let mut card = list::card(app);
    card.detail = detail::content(app, detail);
    card.buttons = side.buttons;
    card.buttons.push(button(ids::FOCUS_CAPTURE, "Nova tarefa"));
    card.shortcuts = side.shortcuts;
    card
}
