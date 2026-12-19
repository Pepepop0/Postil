//! Builds the card for the current screen.

mod common;
mod detail;
mod item;
mod list;

use postil_sdk::Card;

use crate::app::{App, Screen};

pub fn build(app: &App) -> Card {
    match &app.screen {
        Screen::List => list::card(app),
        Screen::Detail(detail) => detail::card(app, detail),
    }
}
