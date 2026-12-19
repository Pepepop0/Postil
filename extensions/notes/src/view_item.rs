//! List rows and their context menu.

use postil_sdk::{Button, Item};

use crate::app::App;
use crate::ids;
use crate::meta::PALETTE;
use crate::record::Rec;
use crate::view_common::button;

pub fn item(app: &App, rec: &Rec) -> Item {
    let sort = app.store.sort;
    Item {
        id: rec.file.clone(),
        title: rec.stem().to_owned(),
        subtitle: Some(rec.preview.clone()).filter(|line| !line.is_empty()),
        meta: Some(app.local().relative(rec.time_for(sort))),
        badge: None,
        url: None,
        color: valid_color(rec),
        pinned: rec.meta.pinned,
        selected: app.ui.selected.as_deref() == Some(rec.file.as_str()),
        menu: menu(app, rec),
        checkbox: None,
    }
}

pub fn valid_color(rec: &Rec) -> Option<String> {
    rec.meta
        .color
        .clone()
        .filter(|color| PALETTE.contains(&color.as_str()))
}

pub fn archived_item(app: &App, rec: &Rec, selected: Option<&str>) -> Item {
    Item {
        id: rec.file.clone(),
        title: rec.stem().to_owned(),
        subtitle: Some(rec.preview.clone()).filter(|line| !line.is_empty()),
        meta: Some(app.local().relative(rec.modified)),
        badge: None,
        url: None,
        color: valid_color(rec),
        pinned: false,
        selected: selected == Some(rec.file.as_str()),
        menu: vec![
            button(ids::RESTORE, "Restaurar"),
            button(ids::DELETE_FOREVER, "Apagar de vez"),
        ],
        checkbox: None,
    }
}

fn menu(app: &App, rec: &Rec) -> Vec<Button> {
    let pin = if rec.meta.pinned {
        "Desafixar"
    } else {
        "Fixar"
    };
    let mut menu = vec![button(ids::PIN, pin)];
    for color in PALETTE {
        menu.push(Button {
            active: rec.meta.color.as_deref() == Some(color),
            color: Some(color.to_owned()),
            ..button(
                &format!("{}{color}", ids::COLOR_PREFIX),
                &format!("Cor: {}", app.settings.color_label(color)),
            )
        });
    }
    menu.push(Button {
        active: rec.meta.color.is_none(),
        ..button(
            &format!("{}{}", ids::COLOR_PREFIX, ids::NONE),
            "Cor: Sem cor",
        )
    });
    for folder in &app.store.folders {
        menu.push(Button {
            active: rec.meta.folder.as_deref() == Some(folder.id.as_str()),
            ..button(
                &format!("{}{}", ids::MOVE_PREFIX, folder.id),
                &format!("Mover para: {}", folder.name),
            )
        });
    }
    menu.push(Button {
        active: rec.meta.folder.is_none(),
        ..button(
            &format!("{}{}", ids::MOVE_PREFIX, ids::NONE),
            "Mover para: Sem pasta",
        )
    });
    menu.push(button(ids::RENAME, "Renomear"));
    menu.push(button(ids::DELETE, "Apagar"));
    menu
}
