//! The weekly timesheet card: informational only, no control creates or changes anything.

use postil_sdk::{Bar, BarsSpec, Card, ColorStyle, Component, Item, ItemsSpec, Metric};

use crate::app_ids::{WEEK_NEXT, WEEK_PREVIOUS, WEEK_THIS};
use crate::state::{Ctx, HourEntry, HoursState};
use crate::time::{format_duration, monday_of, sum_seconds};
use crate::view_common::{Active, REFRESH, TITLE, button, chips, error_line};

fn entry_item(entry: &HourEntry) -> Item {
    Item {
        id: entry.id.clone(),
        title: entry.summary.clone(),
        subtitle: Some(entry.key.clone()),
        meta: Some(format_duration(entry.seconds)),
        badge: None,
        url: None,
        color: None,
        pinned: false,
        selected: false,
        menu: Vec::new(),
        checkbox: None,
    }
}

fn day_entries<'a>(hours: &'a HoursState, ctx: &Ctx, day: i64) -> Vec<&'a HourEntry> {
    let mut entries: Vec<&HourEntry> = hours
        .entries
        .iter()
        .filter(|entry| ctx.local.day(entry.started) == day)
        .collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.started));
    entries
}

fn day_components(hours: &HoursState, ctx: &Ctx, offset: i64) -> Vec<Component> {
    let day = hours.monday.saturating_add(offset);
    let entries = day_entries(hours, ctx, day);
    let weekday = offset < 5;
    if !weekday && entries.is_empty() {
        return Vec::new();
    }
    let total = sum_seconds(entries.iter().map(|entry| entry.seconds));
    let spent = format_duration(total);
    let figures = if weekday {
        format!("{spent} / {}", format_duration(ctx.goal_secs))
    } else {
        spent
    };
    let mut out = vec![
        Component::Heading(format!("{} · {figures}", ctx.local.day_title(day))),
        Component::Items(ItemsSpec {
            items: entries.into_iter().map(entry_item).collect(),
            reorderable: false,
            color_style: ColorStyle::Bar,
        }),
    ];
    if weekday && day <= ctx.local.today() && total < ctx.goal_secs {
        let missing = format_duration(ctx.goal_secs - total);
        out.push(Component::Text(format!("Faltam {missing}")));
    }
    out
}

fn hours_of(secs: u64) -> f32 {
    secs as f32 / 3600.0
}

/// One bar per weekday: logged hours, green once the daily goal is met, today highlighted.
fn week_bars(hours: &HoursState, ctx: &Ctx) -> Component {
    let bars = (0..5)
        .map(|offset| {
            let day = hours.monday.saturating_add(offset);
            let total = sum_seconds(
                day_entries(hours, ctx, day)
                    .into_iter()
                    .map(|entry| entry.seconds),
            );
            let title = ctx.local.day_title(day);
            Bar {
                label: title.split(' ').next().unwrap_or_default().to_owned(),
                value: hours_of(total),
                caption: Some(format_duration(total)),
                color: (total >= ctx.goal_secs).then(|| "verde".to_owned()),
                highlight: day == ctx.local.today(),
            }
        })
        .collect();
    Component::Bars(BarsSpec {
        bars,
        goal: Some(hours_of(ctx.goal_secs)),
    })
}

fn week_navigation(hours: &HoursState, ctx: &Ctx) -> Component {
    let current = hours.monday == monday_of(ctx.local.today());
    Component::Buttons(vec![
        button(WEEK_PREVIOUS, "Semana anterior", false),
        button(WEEK_THIS, "Esta semana", current),
        button(WEEK_NEXT, "Próxima", false),
    ])
}

pub fn card(hours: &HoursState, ctx: &Ctx) -> Card {
    let total = sum_seconds(hours.entries.iter().map(|entry| entry.seconds));
    let goal = format_duration(ctx.goal_secs.saturating_mul(5));
    let partial = if hours.notes.is_empty() {
        ""
    } else {
        " (parcial)"
    };
    let range = format!(
        "Semana de {} a {}",
        ctx.local.day_date(hours.monday),
        ctx.local.day_date(hours.monday.saturating_add(6))
    );
    let mut body = vec![
        chips(Active::Hours, ctx),
        week_navigation(hours, ctx),
        Component::Text(range),
        Component::Metric(Metric {
            label: "Semana".to_owned(),
            value: format!("{} / {goal}{partial}", format_duration(total)),
        }),
        week_bars(hours, ctx),
    ];
    for offset in 0..7 {
        body.extend(day_components(hours, ctx, offset));
    }
    body.extend(hours.notes.iter().cloned().map(Component::Text));
    body.extend(error_line(hours.error.as_deref()));
    Card {
        title: TITLE.to_owned(),
        body,
        buttons: vec![button(REFRESH, "Atualizar", false)],
        shortcuts: Vec::new(),
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}
