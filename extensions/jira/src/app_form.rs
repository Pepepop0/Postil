//! Events of the worklog form and of a list row's menu.

use postil_sdk::Field;

use crate::app::App;
use crate::app_ids::{
    QUICK_LOGS, TIMER_START, WL_CANCEL, WL_COMMENT, WL_DAY_PREFIX, WL_DURATION, WL_DURATION_PREFIX,
    WL_SUBMIT, WL_WEEK_NEXT, WL_WEEK_PREVIOUS,
};
use crate::duration::input_text;
use crate::form::WorklogForm;
use crate::state::View;

impl App {
    pub(crate) fn on_form_input(&mut self, field: Field) {
        let View::Detail(detail) = &mut self.view else {
            return;
        };
        match field.name.as_str() {
            WL_DURATION => detail.form.duration = field.value,
            WL_COMMENT => detail.form.comment = field.value,
            _ => {}
        }
    }

    /// Handles a form action; false when `id` is not one.
    pub(crate) fn on_form_action(&mut self, id: &str) -> Result<bool, String> {
        if id == WL_SUBMIT {
            self.submit_form()?;
            return Ok(true);
        }
        let today = self.local().today();
        let View::Detail(detail) = &mut self.view else {
            return Ok(false);
        };
        let form = &mut detail.form;
        match id {
            WL_CANCEL => *form = WorklogForm::new(today),
            WL_WEEK_PREVIOUS => form.shift_week(-1, today),
            WL_WEEK_NEXT => form.shift_week(1, today),
            other => return Ok(chip(form, other, today)),
        }
        Ok(true)
    }

    /// A row's context menu: the quick logs and the timer.
    pub(crate) fn on_item_menu(&mut self, field: &Field) -> Result<(), String> {
        if let Some((_, _, secs)) = QUICK_LOGS.iter().find(|(id, ..)| *id == field.value) {
            return self.quick_log(&field.name, *secs);
        }
        match field.value.as_str() {
            TIMER_START => self.start_timer_from_menu(&field.name),
            _ => Ok(()),
        }
    }
}

/// A duration or day chip; false when `id` is neither.
fn chip(form: &mut WorklogForm, id: &str, today: i64) -> bool {
    if let Some(secs) = id
        .strip_prefix(WL_DURATION_PREFIX)
        .and_then(|text| text.parse().ok())
    {
        form.duration = input_text(secs);
        return true;
    }
    let Some(day) = id
        .strip_prefix(WL_DAY_PREFIX)
        .and_then(|text| text.parse().ok())
    else {
        return false;
    };
    form.toggle_day(day, today);
    true
}
