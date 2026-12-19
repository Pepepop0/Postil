//! The note card: title, toolbar and the markdown editor or reader.

use postil_sdk::{Button, Card, Component, InputSpec, InputStyle, MarkdownDoc};

use crate::app::{App, Open};
use crate::ids;
use crate::meta::PALETTE;
use crate::view_common::{TITLE, button, messages, shortcut};

pub fn card(app: &App, open: &Open) -> Card {
    let mut body = vec![Component::Input(InputSpec {
        id: ids::INPUT_TITLE.to_owned(),
        value: open.title_draft.clone(),
        placeholder: "Título".to_owned(),
        style: InputStyle::Title,
        autofocus: open.fresh,
    })];
    body.push(Component::Markdown(MarkdownDoc {
        source: open.text.clone(),
        editable: open.editing,
        toggle_action: Some(ids::TOGGLE_EDIT.to_owned()),
        images: true,
    }));
    body.extend(messages(app));
    Card {
        title: TITLE.to_owned(),
        body,
        buttons: toolbar(app, open),
        shortcuts: vec![
            shortcut("escape", ids::BACK),
            shortcut("alt+up", ids::PREVIOUS),
            shortcut("alt+down", ids::NEXT),
        ],
        refresh_secs: None,
        notice: None,
    }
}

fn toolbar(app: &App, open: &Open) -> Vec<Button> {
    let rec = app.store.notes.get(&open.file);
    let pinned = rec.is_some_and(|rec| rec.meta.pinned);
    let current = rec.and_then(|rec| rec.meta.color.as_deref());
    let mut buttons = vec![
        button(ids::BACK, "Voltar"),
        Button {
            active: pinned,
            ..button(ids::PIN, if pinned { "Desafixar" } else { "Fixar" })
        },
    ];
    for color in PALETTE {
        buttons.push(Button {
            active: current == Some(color),
            color: Some(color.to_owned()),
            ..button(&format!("{}{color}", ids::COLOR_PREFIX), "")
        });
    }
    buttons.push(button(
        ids::TOGGLE_EDIT,
        if open.editing { "Ler" } else { "Editar" },
    ));
    buttons.push(button(ids::DELETE, "Apagar"));
    buttons
}
