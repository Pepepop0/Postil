//! The worklog form and the timer button shown under the issue detail.

use postil_sdk::{Button, Component, InputSpec, InputStyle};

use crate::app_ids::{
    TIMER_START, TIMER_STOP, WL_CANCEL, WL_COMMENT, WL_DAY_PREFIX, WL_DURATION, WL_DURATION_PREFIX,
    WL_SUBMIT, WL_WEEK_NEXT, WL_WEEK_PREVIOUS,
};
use crate::form::WorklogForm;
use crate::state::{Ctx, DetailState};
use crate::time::monday_of;
use crate::view_common::button;

const DURATION_CHIPS: [(u64, &str); 6] = [
    (900, "15m"),
    (1800, "30m"),
    (3600, "1h"),
    (7200, "2h"),
    (14_400, "4h"),
    (28_800, "8h"),
];
const WEEKDAYS: i64 = 5;

fn input(id: &str, value: &str, placeholder: &str) -> Component {
    Component::Input(InputSpec {
        id: id.to_owned(),
        value: value.to_owned(),
        placeholder: placeholder.to_owned(),
        style: InputStyle::Normal,
        autofocus: false,
    })
}

fn duration_chips(form: &WorklogForm) -> Component {
    let chosen = form.seconds();
    let chips = DURATION_CHIPS.iter().map(|(secs, label)| {
        let id = format!("{WL_DURATION_PREFIX}{secs}");
        button(&id, label, chosen == Some(*secs))
    });
    Component::Buttons(chips.collect())
}

/// Monday to Friday of the shown week; days after today are left out. The arrows only go
/// back in time, so the next one is missing on the current week.
fn day_chips(form: &WorklogForm, ctx: &Ctx) -> Component {
    let today = ctx.local.today();
    let mut row = vec![button(WL_WEEK_PREVIOUS, "‹", false)];
    for day in (form.monday..form.monday + WEEKDAYS).filter(|day| *day <= today) {
        let label = ctx.local.day_title(day);
        row.push(button(
            &format!("{WL_DAY_PREFIX}{day}"),
            &label,
            form.days.contains(&day),
        ));
    }
    if form.monday < monday_of(today) {
        row.push(button(WL_WEEK_NEXT, "›", false));
    }
    Component::Buttons(row)
}

fn timer_button(ctx: &Ctx) -> Option<Button> {
    if !ctx.timer.enabled {
        return None;
    }
    Some(match ctx.timer.running {
        Some(_) => button(TIMER_STOP, "Parar cronômetro", true),
        None => button(TIMER_START, "Iniciar cronômetro", false),
    })
}

pub fn components(detail: &DetailState, ctx: &Ctx) -> Vec<Component> {
    let form = &detail.form;
    let mut actions = Vec::new();
    if form.ready() {
        actions.push(button(WL_SUBMIT, &form.submit_label(), true));
    }
    actions.push(button(WL_CANCEL, "Cancelar", false));
    actions.extend(timer_button(ctx));
    vec![
        Component::Heading("Apontar horas".to_owned()),
        duration_chips(form),
        input(WL_DURATION, &form.duration, "Duração (1h30, 90m, 1:30, 2d)"),
        day_chips(form, ctx),
        input(WL_COMMENT, &form.comment, "Comentário (opcional)"),
        Component::Buttons(actions),
    ]
}
