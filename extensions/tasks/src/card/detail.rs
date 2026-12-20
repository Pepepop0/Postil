//! The detail card: one task with every field editable.

use postil_sdk::{Button, Card, Component, InputStyle, MarkdownDoc};

use super::common::{REFRESH_SECS, TITLE, button, chip, input, messages, shortcut};
use crate::app::{App, Detail};
use crate::ids;
use crate::labels::{DueKind, date_label, due_kind};
use crate::palette::{self, COLORS};
use crate::task::{REPEATS, Task};

/// The task fields, without the warning and error lines.
pub fn content(app: &App, detail: &Detail) -> Vec<Component> {
    let mut body = vec![input(
        ids::INPUT_TITLE,
        &detail.title,
        "Título",
        InputStyle::Title,
    )];
    if let Some(task) = app.store.get(&detail.id) {
        body.extend(fields(app, detail, task));
    }
    body
}

pub fn card(app: &App, detail: &Detail) -> Card {
    let mut body = content(app, detail);
    body.extend(messages(app));
    Card {
        title: TITLE.to_owned(),
        body,
        buttons: toolbar(app, &detail.id),
        shortcuts: vec![
            shortcut("escape", ids::BACK),
            shortcut("alt+up", ids::PREVIOUS),
            shortcut("alt+down", ids::NEXT),
            shortcut("ctrl+enter", ids::COMPLETE),
        ],
        refresh_secs: Some(REFRESH_SECS),
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}

fn fields(app: &App, detail: &Detail, task: &Task) -> Vec<Component> {
    let mut body = vec![
        Component::Text(deadline(app, task)),
        Component::Buttons(date_chips(app, task)),
        input(
            ids::INPUT_DATE,
            &detail.date,
            "Outra data: sexta, 15/11, em 3 dias…",
            InputStyle::Normal,
        ),
        input(
            ids::INPUT_TIME,
            &detail.time,
            "Hora: 15h, 15:30",
            InputStyle::Normal,
        ),
        input(
            ids::INPUT_REMINDERS,
            &detail.reminders,
            "Lembretes: 10h, 12h30",
            InputStyle::Normal,
        ),
    ];
    let times = task.times();
    if times.len() > 1 {
        body.push(Component::Buttons(reminder_chips(task)));
    }
    body.push(Component::Buttons(priority_chips(task)));
    body.push(Component::Buttons(color_chips(task)));
    body.push(Component::Buttons(repeat_chips(task)));
    body.push(Component::Markdown(MarkdownDoc {
        source: task.description.clone(),
        editable: detail.editing,
        toggle_action: Some(ids::TOGGLE_EDIT.to_owned()),
        images: false,
    }));
    body
}

fn deadline(app: &App, task: &Task) -> String {
    let local = app.local;
    let Some(date) = task.effective_date(local.today()) else {
        return "Sem prazo".to_owned();
    };
    let label = date_label(date, task.time, local);
    match due_kind(date, task.time, local) {
        DueKind::Overdue => format!("Prazo: {label} · atrasada"),
        _ => format!("Prazo: {label}"),
    }
}

fn date_chips(app: &App, task: &Task) -> Vec<Button> {
    let today = app.local.today();
    let shortcuts = [
        (ids::TODAY, "Hoje", Some(today)),
        (ids::TOMORROW, "Amanhã", Some(today.plus_days(1))),
        (ids::WEEKEND, "Fim de semana", Some(today.next_weekday(7))),
        (
            ids::NEXT_WEEK,
            "Próx. semana",
            Some(today.plus_days(1).next_weekday(2)),
        ),
        (ids::NONE, "Sem data", None),
    ];
    shortcuts
        .into_iter()
        .map(|(name, label, date)| {
            let id = format!("{}{name}", ids::DATE_PREFIX);
            chip(&id, label, task.date == date)
        })
        .collect()
}

fn reminder_chips(task: &Task) -> Vec<Button> {
    task.times()
        .into_iter()
        .map(|time| {
            let id = format!("{}{time}", ids::REMINDER_REMOVE_PREFIX);
            button(&id, &format!("Tirar {time}"))
        })
        .collect()
}

fn priority_chips(task: &Task) -> Vec<Button> {
    (1..=4u8)
        .map(|level| {
            let id = format!("{}{level}", ids::PRIORITY_PREFIX);
            let label = format!("P{level} {}", palette::priority_name(level));
            chip(&id, &label, task.priority == level)
        })
        .collect()
}

fn color_chips(task: &Task) -> Vec<Button> {
    let none = format!("{}{}", ids::COLOR_PREFIX, ids::NONE);
    let mut chips = vec![chip(&none, "Sem cor", task.color.is_none())];
    for color in COLORS {
        let id = format!("{}{color}", ids::COLOR_PREFIX);
        chips.push(Button {
            color: Some(color.to_owned()),
            ..chip(&id, "", task.color.as_deref() == Some(color))
        });
    }
    chips
}

fn repeat_chips(task: &Task) -> Vec<Button> {
    let none = format!("{}{}", ids::REPEAT_PREFIX, ids::NONE);
    let mut chips = vec![chip(&none, "Não repete", task.repeat.is_none())];
    for repeat in REPEATS {
        let id = format!("{}{}", ids::REPEAT_PREFIX, repeat.id());
        chips.push(chip(&id, repeat.label(), task.repeat == Some(repeat)));
    }
    chips
}

fn toolbar(app: &App, id: &str) -> Vec<Button> {
    let task = app.store.get(id);
    let done = task.is_some_and(|task| task.done);
    let event = task.is_some_and(|task| task.event);
    vec![
        button(ids::BACK, "Voltar"),
        button(ids::COMPLETE, if done { "Reabrir" } else { "Concluir" }),
        chip(ids::EVENT, "Evento", event),
        button(ids::DELETE, "Apagar"),
    ]
}
