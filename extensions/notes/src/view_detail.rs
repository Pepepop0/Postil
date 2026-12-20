//! The note card: title, toolbar and the markdown editor or reader.

use postil_sdk::{Button, Card, Component, InputSpec, InputStyle, MarkdownDoc, Shortcut};

use crate::app::{App, Open};
use crate::ids;
use crate::meta::PALETTE;
use crate::view_common::{TITLE, button, messages, shortcut};

pub fn card(app: &App, open: &Open) -> Card {
    let mut body = editor(app, open);
    body.extend(messages(app));
    Card {
        title: TITLE.to_owned(),
        body,
        buttons: toolbar(app, open),
        shortcuts: shortcuts(),
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}

pub fn shortcuts() -> Vec<Shortcut> {
    vec![
        shortcut("escape", ids::BACK),
        shortcut("alt+up", ids::PREVIOUS),
        shortcut("alt+down", ids::NEXT),
        shortcut("ctrl+r", ids::REFRESH),
    ]
}

/// Title, markdown and stats of the open note.
pub fn editor(app: &App, open: &Open) -> Vec<Component> {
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
    body.push(stats(app, open));
    body
}

/// `N palavras · editada <relative time>`.
fn stats(app: &App, open: &Open) -> Component {
    // Bare markdown markers (`#`, `-`) are not words.
    let words = (open.text.split_whitespace())
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count();
    let noun = if words == 1 { "palavra" } else { "palavras" };
    let edited = app
        .store
        .notes
        .get(&open.file)
        .map_or_else(String::new, |rec| {
            format!(" · editada {}", app.local().relative(rec.modified))
        });
    Component::Text(format!("{words} {noun}{edited}"))
}

pub fn toolbar(app: &App, open: &Open) -> Vec<Button> {
    let rec = app.store.notes.get(&open.file);
    let pinned = rec.is_some_and(|rec| rec.meta.pinned);
    let current = rec.and_then(|rec| rec.meta.color.as_deref());
    let mut buttons = vec![
        button(ids::BACK, if app.expanded { "Fechar" } else { "Voltar" }),
        Button {
            active: pinned,
            ..button(ids::PIN, if pinned { "Desafixar" } else { "Fixar" })
        },
    ];
    for color in PALETTE {
        buttons.push(Button {
            active: current == Some(color),
            color: Some(color.to_owned()),
            ..button(
                &format!("{}{color}", ids::COLOR_PREFIX),
                app.settings.custom_color_name(color).unwrap_or(""),
            )
        });
    }
    buttons.push(button(
        ids::TOGGLE_EDIT,
        if open.editing { "Ler" } else { "Editar" },
    ));
    buttons.push(button(ids::DELETE, "Apagar"));
    buttons
}
