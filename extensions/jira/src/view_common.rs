//! Pieces shared by the list, detail and hours cards.

use postil_sdk::{Button, Component, Item};

use crate::app_ids::{QUICK_LOGS, TIMER_START};
use crate::jql::Filter;
use crate::model::Issue;
use crate::state::Ctx;
use crate::time::parse_timestamp;

pub const TITLE: &str = "Jira";
pub const REFRESH: &str = "refresh";
pub const HOURS: &str = "hours";

#[derive(Clone, Copy)]
pub enum Active {
    Filter(Filter),
    Hours,
}

pub fn button(id: &str, label: &str, active: bool) -> Button {
    Button {
        id: id.to_owned(),
        label: label.to_owned(),
        active,
        color: None,
        drop_target: false,
    }
}

pub fn chips(active: Active, ctx: &Ctx) -> Component {
    let custom = (0..ctx.custom.len()).map(Filter::Custom);
    let filters = Filter::BUILT_IN.into_iter().chain(custom);
    let mut row: Vec<Button> = filters
        .map(|filter| {
            let on = matches!(active, Active::Filter(current) if current == filter);
            button(&filter.id(), &filter.label(ctx.custom), on)
        })
        .collect();
    row.push(button(HOURS, "Horas", matches!(active, Active::Hours)));
    Component::Buttons(row)
}

/// The error line goes after the content so components keep their positions.
pub fn error_line(error: Option<&str>) -> Option<Component> {
    error.map(|message| Component::Text(format!("Erro: {message}")))
}

fn category_color(key: &str) -> Option<&'static str> {
    match key {
        "new" => Some("cinza"),
        "indeterminate" => Some("azul"),
        "done" => Some("verde"),
        _ => None,
    }
}

fn issue_menu(ctx: &Ctx) -> Vec<Button> {
    let quick = QUICK_LOGS
        .iter()
        .map(|(id, label, _)| button(id, label, false));
    let timer = ctx
        .timer
        .enabled
        .then(|| button(TIMER_START, "Iniciar cronômetro", false));
    quick.chain(timer).collect()
}

/// A list row. It has no url, so a click reaches the extension as `item-clicked`.
pub fn issue_item(issue: &Issue, ctx: &Ctx) -> Item {
    let fields = &issue.fields;
    let named = |value: &Option<crate::model::Named>| value.as_ref().and_then(|n| n.name.clone());
    let parts = [
        Some(issue.key.clone()),
        named(&fields.issuetype),
        named(&fields.priority),
    ];
    let subtitle: Vec<String> = parts.into_iter().flatten().collect();
    let status = fields.status.as_ref();
    let color = status
        .and_then(|s| s.category.as_ref())
        .and_then(|c| c.key.as_deref())
        .and_then(category_color);
    Item {
        id: issue.key.clone(),
        title: fields.summary.clone().unwrap_or_default(),
        subtitle: Some(subtitle.join(" · ")),
        meta: fields
            .updated
            .as_deref()
            .and_then(parse_timestamp)
            .map(|secs| ctx.local.relative(secs)),
        badge: status.and_then(|s| s.name.clone()),
        url: None,
        color: color.map(str::to_owned),
        pinned: false,
        selected: false,
        menu: issue_menu(ctx),
        checkbox: None,
    }
}
