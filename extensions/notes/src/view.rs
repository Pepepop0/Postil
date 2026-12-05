//! Pure rendering of the note card.

use postil_sdk::{Button, Card, Component, MarkdownDoc};

pub const TOGGLE_EDIT: &str = "toggle-edit";

pub fn card(source: &str, editing: bool) -> Card {
    let label = if editing { "Ler" } else { "Editar" };
    Card {
        title: "Nota".to_owned(),
        body: vec![Component::Markdown(MarkdownDoc {
            source: source.to_owned(),
            editable: editing,
        })],
        buttons: vec![Button {
            id: TOGGLE_EDIT.to_owned(),
            label: label.to_owned(),
        }],
    }
}
