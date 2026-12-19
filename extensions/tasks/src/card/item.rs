//! List rows and their context menu.

use postil_sdk::{Button, Checkbox, Item};

use super::common::{button, chip};
use crate::app::App;
use crate::ids;
use crate::labels::{DueKind, date_label, due_kind, relative};
use crate::palette::{self, COLORS};
use crate::task::Task;

pub fn item(app: &App, task: &Task) -> Item {
    Item {
        id: task.id.clone(),
        title: task.title.clone(),
        subtitle: Some(details(task)).filter(|text| !text.is_empty()),
        meta: meta(app, task),
        badge: (task.priority < 4).then(|| format!("P{}", task.priority)),
        url: None,
        color: task.color.clone().filter(|color| palette::is_color(color)),
        pinned: false,
        selected: app.ui.selected.as_deref() == Some(task.id.as_str()),
        menu: menu(task),
        checkbox: Some(Checkbox {
            checked: task.done,
            color: palette::priority_color(task.priority).map(str::to_owned),
        }),
    }
}

/// Extra times, repeat and event marks.
fn details(task: &Task) -> String {
    let mut parts = Vec::new();
    let times = task.times();
    if times.len() > 1 {
        let times: Vec<String> = times.iter().map(ToString::to_string).collect();
        parts.push(format!("Lembretes {}", times.join(" · ")));
    }
    if let Some(repeat) = task.repeat {
        parts.push(repeat.label().to_owned());
    }
    if task.event {
        parts.push("Evento".to_owned());
    }
    parts.join(" · ")
}

fn meta(app: &App, task: &Task) -> Option<String> {
    let local = app.local;
    if task.done {
        let at = task.done_at?;
        return Some(format!("Concluída {}", relative(at, local)));
    }
    let date = task.effective_date(local.today())?;
    let label = date_label(date, task.time, local);
    match due_kind(date, task.time, local) {
        DueKind::Overdue => Some(format!("{label} · atrasada")),
        _ => Some(label),
    }
}

fn menu(task: &Task) -> Vec<Button> {
    let complete = match (task.done, task.repeat) {
        (true, _) => "Reabrir",
        (false, Some(_)) => "Feita (vai para a próxima)",
        (false, None) => "Concluir",
    };
    let date = |name: &str| format!("{}{name}", ids::DATE_PREFIX);
    let mut menu = vec![
        button(ids::COMPLETE, complete),
        button(&date(ids::TODAY), "Prazo: Hoje"),
        button(&date(ids::TOMORROW), "Prazo: Amanhã"),
        button(&date(ids::NEXT_WEEK), "Prazo: Próxima semana"),
        button(&date(ids::NONE), "Prazo: Sem data"),
    ];
    for level in 1..=4u8 {
        let id = format!("{}{level}", ids::PRIORITY_PREFIX);
        let label = format!("Prioridade: P{level} {}", palette::priority_name(level));
        menu.push(chip(&id, &label, task.priority == level));
    }
    for color in COLORS {
        let id = format!("{}{color}", ids::COLOR_PREFIX);
        menu.push(Button {
            color: Some(color.to_owned()),
            ..chip(
                &id,
                &format!("Cor: {color}"),
                task.color.as_deref() == Some(color),
            )
        });
    }
    let none = format!("{}{}", ids::COLOR_PREFIX, ids::NONE);
    menu.push(chip(&none, "Cor: Sem cor", task.color.is_none()));
    menu.push(button(ids::DELETE, "Apagar"));
    menu
}
