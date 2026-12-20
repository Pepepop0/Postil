//! The list card: search, folder chips, toolbar and the rows.

use postil_sdk::{Button, Card, Component, InputSpec, InputStyle, ItemsSpec};

use crate::app::{App, Form};
use crate::ids;
use crate::listing::{Filter, Group, by_day};
use crate::record::Rec;
use crate::view_common::{TITLE, button, messages, shortcut};
use crate::view_item::item;

pub fn card(app: &App) -> Card {
    let visible = app
        .store
        .visible(&app.ui.filter, app.ui.color.as_deref(), &app.ui.query);
    let mut body = vec![search(app)];
    body.push(Component::Buttons(chips(app)));
    body.extend(folder_tools(app));
    body.extend(form(app));
    body.extend(rows(app, &visible));
    body.extend(messages(app));
    Card {
        title: TITLE.to_owned(),
        body,
        buttons: toolbar(app),
        shortcuts: vec![
            shortcut("ctrl+n", ids::NEW),
            shortcut("ctrl+f", ids::FOCUS_SEARCH),
            shortcut("ctrl+r", ids::REFRESH),
            shortcut("up", ids::SELECT_UP),
            shortcut("down", ids::SELECT_DOWN),
            shortcut("enter", ids::OPEN_SELECTED),
            shortcut("delete", ids::DELETE_SELECTED),
            shortcut("ctrl+p", ids::PIN_SELECTED),
            shortcut("escape", ids::ESCAPE),
        ],
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}

fn input(id: &str, value: &str, placeholder: &str, autofocus: bool) -> Component {
    Component::Input(InputSpec {
        id: id.to_owned(),
        value: value.to_owned(),
        placeholder: placeholder.to_owned(),
        style: if id == ids::INPUT_SEARCH {
            InputStyle::Search
        } else {
            InputStyle::Normal
        },
        autofocus,
    })
}

fn search(app: &App) -> Component {
    let free = matches!(app.ui.form, Form::Closed);
    let focus = free && app.ui.focus_search;
    input(ids::INPUT_SEARCH, &app.ui.query, "Buscar notas", focus)
}

fn chip(id: &str, label: &str, count: usize, active: bool) -> Button {
    Button {
        active,
        drop_target: true,
        ..button(id, &format!("{label} ({count})"))
    }
}

fn chips(app: &App) -> Vec<Button> {
    let counts = app.store.counts();
    let mut chips = if app.expanded {
        Vec::new()
    } else {
        folder_chips(app)
    };
    chips.push(chip(ids::CHIP_ARCHIVE, "Arquivo", counts.archived, false));
    chips.push(Button {
        drop_target: false,
        ..button(ids::FOLDER_NEW, "+ Pasta")
    });
    chips.extend(color_chips(app, &counts.colors));
    chips
}

/// The folder filters; the side panel replaces them in an expanded card.
fn folder_chips(app: &App) -> Vec<Button> {
    let counts = app.store.counts();
    let filter = &app.ui.filter;
    let mut chips = vec![
        chip(ids::CHIP_ALL, "Todas", counts.all, *filter == Filter::All),
        chip(
            ids::CHIP_NONE,
            "Sem pasta",
            counts.no_folder,
            *filter == Filter::NoFolder,
        ),
    ];
    for (folder, count) in app.store.folders.iter().zip(&counts.folders) {
        let id = format!("{}{}", ids::CHIP_FOLDER_PREFIX, folder.id);
        let active = *filter == Filter::Folder(folder.id.clone());
        chips.push(chip(&id, &folder.name, *count, active));
    }
    chips
}

/// One chip per color in use; picking it filters the list, picking it again clears it.
fn color_chips(app: &App, colors: &[(&'static str, usize)]) -> Vec<Button> {
    let chips = colors.iter().map(|&(color, count)| Button {
        active: app.ui.color.as_deref() == Some(color),
        color: Some(color.to_owned()),
        ..button(
            &format!("{}{color}", ids::CHIP_COLOR_PREFIX),
            &format!("{} ({count})", app.settings.color_label(color)),
        )
    });
    chips.collect()
}

/// Rename and delete for the selected real folder.
fn folder_tools(app: &App) -> Option<Component> {
    let Filter::Folder(_) = app.ui.filter else {
        return None;
    };
    Some(Component::Buttons(vec![
        button(ids::FOLDER_RENAME, "Renomear pasta"),
        button(ids::FOLDER_DELETE, "Apagar pasta"),
    ]))
}

fn form(app: &App) -> Option<Component> {
    Some(match &app.ui.form {
        Form::Closed => return None,
        Form::NewFolder(draft) => input(ids::INPUT_NEW_FOLDER, draft, "Nome da pasta", true),
        Form::RenameFolder { draft, .. } => {
            input(ids::INPUT_RENAME_FOLDER, draft, "Novo nome da pasta", true)
        }
        Form::RenameNote { draft, .. } => {
            input(ids::INPUT_RENAME_NOTE, draft, "Novo nome da nota", true)
        }
    })
}

pub(crate) fn toolbar(app: &App) -> Vec<Button> {
    vec![
        button(ids::NEW, "Nova nota"),
        button(ids::SORT, &format!("Ordem: {}", app.store.sort.label())),
        Button {
            active: app.store.day_grouping,
            ..button(ids::GROUP, "Por dia")
        },
    ]
}

fn rows(app: &App, visible: &[&Rec]) -> Vec<Component> {
    if visible.is_empty() {
        let empty = if app.ui.query.trim().is_empty() {
            "Nenhuma nota aqui."
        } else {
            "Nada encontrado."
        };
        return vec![Component::Text(empty.to_owned())];
    }
    let sort = app.store.sort;
    let groups = if app.store.day_grouping {
        by_day(visible, sort, app.local())
    } else {
        vec![Group {
            label: None,
            recs: visible.to_vec(),
        }]
    };
    let mut body = Vec::new();
    for group in groups {
        if let Some(label) = group.label {
            body.push(Component::Heading(label));
        }
        let items = group.recs.iter().map(|rec| item(app, rec)).collect();
        body.push(Component::Items(ItemsSpec {
            items,
            reorderable: true,
            color_style: app.settings.color_style,
        }));
    }
    body
}
