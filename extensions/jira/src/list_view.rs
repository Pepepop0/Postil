//! The issue list card: search, filter chips, metric and rows.

use postil_sdk::{Card, ColorStyle, Component, InputSpec, InputStyle, ItemsSpec, Metric};

use crate::app_ids::{LOAD_MORE, SEARCH, TEST_CONNECTION, TIMER_STOP};
use crate::state::{Ctx, ListState};
use crate::view_common::{Active, REFRESH, TITLE, button, chips, error_line, issue_item};

fn metric(list: &ListState) -> Component {
    let label = if list.filter.is_open() && list.query.is_empty() {
        "Abertas"
    } else {
        "Resultados"
    };
    let more = if list.next.is_some() { "+" } else { "" };
    Component::Metric(Metric {
        label: label.to_owned(),
        value: format!("{}{more}", list.issues.len()),
    })
}

/// `KEY h:mm:ss` and the stop button, while a timer runs.
fn timer_banner(ctx: &Ctx) -> Vec<Component> {
    let Some(timer) = ctx.timer.running else {
        return Vec::new();
    };
    vec![
        Component::Text(format!("{} {}", timer.key, timer.clock(ctx.local.now))),
        Component::Buttons(vec![button(TIMER_STOP, "Parar", true)]),
    ]
}

pub fn card(list: &ListState, ctx: &Ctx) -> Card {
    let mut body = timer_banner(ctx);
    body.extend([
        Component::Input(InputSpec {
            id: SEARCH.to_owned(),
            value: list.draft.clone(),
            placeholder: "Buscar por texto ou chave (ex.: ARCH-12)".to_owned(),
            style: InputStyle::Search,
            autofocus: true,
        }),
        chips(Active::Filter(list.filter), ctx),
        Component::Buttons(vec![button(TEST_CONNECTION, "Testar conexão", false)]),
    ]);
    if let Some(sprint) = &list.sprint {
        body.push(Component::Heading(sprint.name.clone()));
    }
    body.push(metric(list));
    body.push(Component::Items(ItemsSpec {
        items: list
            .issues
            .iter()
            .map(|issue| issue_item(issue, ctx))
            .collect(),
        reorderable: false,
        color_style: ColorStyle::Bar,
    }));
    body.extend(list.notice.clone().map(Component::Text));
    body.extend(error_line(list.error.as_deref()));
    let mut buttons = vec![button(REFRESH, "Atualizar", false)];
    if list.can_load_more() {
        buttons.push(button(LOAD_MORE, "Carregar mais", false));
    }
    Card {
        title: TITLE.to_owned(),
        body,
        buttons,
        shortcuts: Vec::new(),
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}
