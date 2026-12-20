//! The list card: quick add, view chips and the grouped rows.

use postil_sdk::{Button, Card, ColorStyle, Component, InputSpec, InputStyle, ItemsSpec};

use super::common::{REFRESH_SECS, TITLE, button, chip, messages, shortcut};
use super::item::item;
use crate::app::App;
use crate::ids;
use crate::quickadd;
use crate::views::{self, VIEWS, View};

pub fn card(app: &App) -> Card {
    let mut body = vec![capture(app)];
    body.push(Component::Text(preview(app)));
    body.push(Component::Buttons(view_chips(app)));
    body.extend(rows(app));
    body.extend(messages(app));
    Card {
        title: TITLE.to_owned(),
        body,
        buttons: vec![button(ids::FOCUS_CAPTURE, "Nova tarefa")],
        shortcuts: vec![
            shortcut("ctrl+enter", ids::COMPLETE_SELECTED),
            shortcut("ctrl+n", ids::FOCUS_CAPTURE),
            shortcut("up", ids::SELECT_UP),
            shortcut("down", ids::SELECT_DOWN),
            shortcut("enter", ids::OPEN_SELECTED),
            shortcut("delete", ids::DELETE_SELECTED),
            shortcut("escape", ids::ESCAPE),
        ],
        refresh_secs: Some(REFRESH_SECS),
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}

fn capture(app: &App) -> Component {
    Component::Input(InputSpec {
        id: ids::INPUT_CAPTURE.to_owned(),
        value: app.ui.capture.clone(),
        placeholder: "Nova tarefa: amanhã 15h p1 #vermelho".to_owned(),
        style: InputStyle::Normal,
        autofocus: app.ui.focus_capture,
    })
}

fn preview(app: &App) -> String {
    let parsed = quickadd::parse(&app.ui.capture, app.local);
    quickadd::preview(&parsed, app.local)
}

fn view_chips(app: &App) -> Vec<Button> {
    let today = app.local.today();
    VIEWS
        .into_iter()
        .map(|view| {
            let count = match view {
                View::Today => views::due_count(&app.store.tasks, today),
                View::All => views::pending_count(&app.store.tasks, today),
                _ => 0,
            };
            let label = match count {
                0 => view.label().to_owned(),
                count => format!("{} ({count})", view.label()),
            };
            let id = format!("{}{}", ids::VIEW_PREFIX, view.id());
            chip(&id, &label, app.ui.view == view)
        })
        .collect()
}

fn rows(app: &App) -> Vec<Component> {
    let options = views::Options {
        completed_in_today: app.settings.completed_in_today,
    };
    let groups = views::build(&app.store.tasks, app.ui.view, app.local, options);
    if groups.is_empty() {
        return vec![Component::Text(app.ui.view.empty_text().to_owned())];
    }
    let mut body = Vec::new();
    for group in groups {
        body.push(Component::Heading(format!(
            "{} · {}",
            group.title,
            group.tasks.len()
        )));
        body.push(Component::Items(ItemsSpec {
            items: group.tasks.iter().map(|task| item(app, task)).collect(),
            reorderable: false,
            color_style: ColorStyle::Bar,
        }));
    }
    body
}
