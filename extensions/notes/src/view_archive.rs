//! The archive card: archived notes with a read-only preview.

use postil_sdk::{Card, Component, ItemsSpec, MarkdownDoc};

use crate::app::App;
use crate::ids;
use crate::view_common::{TITLE, button, messages, shortcut};
use crate::view_item::archived_item;

pub fn card(app: &App, selected: Option<&str>) -> Card {
    let recs = app.store.archived_sorted();
    let mut body = Vec::new();
    if recs.is_empty() {
        body.push(Component::Text("O arquivo está vazio.".to_owned()));
    } else {
        let items = recs
            .iter()
            .map(|rec| archived_item(app, rec, selected))
            .collect();
        body.push(Component::Items(ItemsSpec {
            items,
            reorderable: false,
            color_style: app.settings.color_style,
        }));
    }
    body.extend(preview(app, selected));
    body.extend(messages(app));
    Card {
        title: TITLE.to_owned(),
        body,
        buttons: vec![
            button(ids::BACK, "Voltar"),
            button(ids::EMPTY_ARCHIVE, "Esvaziar arquivo"),
        ],
        shortcuts: vec![
            shortcut("escape", ids::BACK),
            shortcut("ctrl+r", ids::REFRESH),
        ],
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}

fn preview(app: &App, selected: Option<&str>) -> Vec<Component> {
    let Some(rec) = selected.and_then(|file| app.store.archive.get(file)) else {
        return Vec::new();
    };
    vec![
        Component::Heading(rec.stem().to_owned()),
        Component::Markdown(MarkdownDoc {
            source: rec.body.clone(),
            editable: false,
            toggle_action: None,
            images: true,
        }),
        Component::Buttons(vec![
            button(ids::RESTORE, "Restaurar"),
            button(ids::DELETE_FOREVER, "Apagar de vez"),
        ]),
    ]
}
