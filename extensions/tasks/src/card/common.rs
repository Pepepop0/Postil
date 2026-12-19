//! Pieces shared by the card builders.

use postil_sdk::{Button, Component, InputSpec, InputStyle, Shortcut};

use crate::app::App;

pub const TITLE: &str = "Tarefas";
/// Reminders and the clock-based views are re-evaluated this often.
pub const REFRESH_SECS: u32 = 30;

pub fn button(id: &str, label: &str) -> Button {
    Button {
        id: id.to_owned(),
        label: label.to_owned(),
        active: false,
        color: None,
        drop_target: false,
    }
}

pub fn chip(id: &str, label: &str, active: bool) -> Button {
    Button {
        active,
        ..button(id, label)
    }
}

pub fn shortcut(keys: &str, action: &str) -> Shortcut {
    Shortcut {
        keys: keys.to_owned(),
        action: action.to_owned(),
    }
}

pub fn input(id: &str, value: &str, placeholder: &str, style: InputStyle) -> Component {
    Component::Input(InputSpec {
        id: id.to_owned(),
        value: value.to_owned(),
        placeholder: placeholder.to_owned(),
        style,
        autofocus: false,
    })
}

/// The warning and error lines that go at the end of every card.
pub fn messages(app: &App) -> Vec<Component> {
    let warnings = app.warnings.iter().map(|text| format!("Aviso: {text}"));
    let errors = app.error.iter().map(|text| format!("Erro: {text}"));
    warnings.chain(errors).map(Component::Text).collect()
}
