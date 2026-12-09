//! Pieces shared by the card builders.

use postil_sdk::{Button, Component, Shortcut};

use crate::app::App;

pub const TITLE: &str = "Notas";

pub fn button(id: &str, label: &str) -> Button {
    Button {
        id: id.to_owned(),
        label: label.to_owned(),
        active: false,
        color: None,
        drop_target: false,
    }
}

pub fn shortcut(keys: &str, action: &str) -> Shortcut {
    Shortcut {
        keys: keys.to_owned(),
        action: action.to_owned(),
    }
}

/// The error and notice lines that go on top of every card.
pub fn messages(app: &App) -> Vec<Component> {
    let errors = app.error.iter().chain(app.store.meta_error.iter());
    errors
        .map(|error| Component::Text(format!("Erro: {error}")))
        .chain(
            app.notices
                .iter()
                .map(|notice| Component::Text(format!("Aviso: {notice}"))),
        )
        .collect()
}
