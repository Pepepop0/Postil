//! The issue detail card: one Markdown document built from the issue, comments and worklogs.

use postil_sdk::{Card, ColorStyle, Component, Item, ItemsSpec, MarkdownDoc, Shortcut};

use crate::adf;
use crate::app_ids::BACK;
use crate::endpoints::browse;
use crate::form_view;
use crate::model::{Comment, Fields, Named, Person, Worklog};
use crate::state::{Ctx, DetailData, DetailState};
use crate::time::{format_duration, parse_timestamp, sum_seconds};
use crate::view_common::{REFRESH, TITLE, button, error_line};

fn named(value: &Option<Named>) -> Option<String> {
    value.as_ref().and_then(|n| n.name.clone())
}

fn person(value: &Option<Person>) -> Option<String> {
    value.as_ref().map(|p| p.name().to_owned())
}

fn seconds(value: Option<u64>) -> Option<String> {
    value.map(format_duration)
}

fn parent(fields: &Fields) -> Option<String> {
    let parent = fields.parent.as_ref()?;
    let key = parent.key.as_deref()?;
    let summary = parent.fields.as_ref().and_then(|f| f.summary.as_deref());
    Some(summary.map_or_else(|| key.to_owned(), |s| format!("{key} {s}")))
}

fn project(fields: &Fields) -> Option<String> {
    let project = fields.project.as_ref()?;
    match (project.name.as_deref(), project.key.as_deref()) {
        (Some(name), Some(key)) => Some(format!("{name} ({key})")),
        (name, key) => name.or(key).map(str::to_owned),
    }
}

fn metadata(fields: &Fields, ctx: &Ctx) -> String {
    let date = |text: &Option<String>| {
        let secs = text.as_deref().and_then(parse_timestamp)?;
        Some(ctx.local.date(secs))
    };
    let labels = (!fields.labels.is_empty()).then(|| fields.labels.join(", "));
    let rows = [
        (
            "Status",
            fields.status.as_ref().and_then(|s| s.name.clone()),
        ),
        ("Tipo", named(&fields.issuetype)),
        ("Prioridade", named(&fields.priority)),
        ("Responsável", person(&fields.assignee)),
        ("Relator", person(&fields.reporter)),
        ("Etiquetas", labels),
        ("Projeto", project(fields)),
        ("Pai", parent(fields)),
        ("Tempo gasto", seconds(fields.timespent)),
        ("Estimativa original", seconds(fields.timeoriginalestimate)),
        ("Restante", seconds(fields.timeestimate)),
        ("Criada", date(&fields.created)),
        ("Atualizada", date(&fields.updated)),
    ];
    let lines: Vec<String> = rows
        .into_iter()
        .filter_map(|(label, value)| value.map(|v| format!("- **{label}:** {}", one_line(&v))))
        .collect();
    lines.join("\n")
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn comment(comment: &Comment, ctx: &Ctx) -> String {
    let author = comment.author.as_ref().map_or("?", Person::name);
    let when = comment
        .created
        .as_deref()
        .and_then(parse_timestamp)
        .map(|secs| format!(" · {}", ctx.local.relative(secs)))
        .unwrap_or_default();
    let body = comment
        .body
        .as_ref()
        .map(adf::to_markdown)
        .unwrap_or_default();
    format!("**{author}**{when}\n\n{body}")
}

fn comments(data: &DetailData, ctx: &Ctx) -> String {
    if data.comments.is_empty() {
        return "## Comentários\n\n_Nenhum comentário._".to_owned();
    }
    let rendered: Vec<String> = data.comments.iter().map(|c| comment(c, ctx)).collect();
    format!("## Comentários\n\n{}", rendered.join("\n\n"))
}

fn worklog_line(worklog: &Worklog, ctx: &Ctx) -> String {
    let author = worklog.author.as_ref().map_or("?", Person::name);
    let spent = format_duration(worklog.seconds.unwrap_or(0));
    let date = worklog
        .started
        .as_deref()
        .and_then(parse_timestamp)
        .map(|secs| format!(" · {}", ctx.local.date(secs)))
        .unwrap_or_default();
    format!("- {author} · {spent}{date}")
}

fn worklogs(data: &DetailData, ctx: &Ctx) -> String {
    if data.worklogs.is_empty() {
        return "## Horas lançadas\n\n_Nenhuma hora lançada._".to_owned();
    }
    let total = sum_seconds(data.worklogs.iter().filter_map(|w| w.seconds));
    let shown = data.worklogs.len() as u64;
    let partial = match data.worklog_total {
        Some(all) if all > shown => format!(" (parcial: {shown} de {all} apontamentos)"),
        _ => String::new(),
    };
    let lines: Vec<String> = data.worklogs.iter().map(|w| worklog_line(w, ctx)).collect();
    format!(
        "## Horas lançadas\n\n{}\n\n**Total:** {}{partial}",
        lines.join("\n"),
        format_duration(total)
    )
}

pub fn markdown(data: &DetailData, ctx: &Ctx) -> String {
    let description = data
        .issue
        .fields
        .description
        .as_ref()
        .map(adf::to_markdown)
        .filter(|text| !text.trim().is_empty())
        .map(|text| format!("## Descrição\n\n{text}"));
    let sections = [
        Some(metadata(&data.issue.fields, ctx)),
        description,
        Some(comments(data, ctx)),
        Some(worklogs(data, ctx)),
    ];
    let sections: Vec<String> = sections
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect();
    sections.join("\n\n")
}

pub fn card(detail: &DetailState, ctx: &Ctx) -> Card {
    let key = &detail.key;
    let summary = detail.data.issue.fields.summary.as_deref().unwrap_or("");
    let link = Item {
        id: "open".to_owned(),
        title: format!("Abrir {key} no navegador"),
        subtitle: None,
        meta: None,
        badge: None,
        url: Some(browse(ctx.base, key)),
        color: None,
        pinned: false,
        selected: false,
        menu: Vec::new(),
        checkbox: None,
    };
    let mut body = vec![
        Component::Heading(format!("{key} {summary}")),
        Component::Items(ItemsSpec {
            items: vec![link],
            reorderable: false,
            color_style: ColorStyle::Bar,
        }),
        Component::Markdown(MarkdownDoc {
            source: markdown(&detail.data, ctx),
            editable: false,
            toggle_action: None,
            images: false,
        }),
    ];
    body.extend(form_view::components(detail, ctx));
    body.extend(error_line(detail.error.as_deref()));
    Card {
        title: TITLE.to_owned(),
        body,
        buttons: vec![
            button(BACK, "Voltar", false),
            button(REFRESH, "Atualizar", false),
        ],
        shortcuts: vec![Shortcut {
            keys: "escape".to_owned(),
            action: BACK.to_owned(),
        }],
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}
