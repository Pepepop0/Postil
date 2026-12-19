//! The worklog form of the issue detail: duration, comment and the days to log.

use std::collections::BTreeSet;

use crate::duration::parse_duration;
use crate::time::{format_duration, monday_of};

/// `days` are local day numbers.
pub struct WorklogForm {
    pub duration: String,
    pub comment: String,
    pub days: BTreeSet<i64>,
    /// Local day number of the Monday of the week whose days are shown.
    pub monday: i64,
}

fn is_weekday(day: i64) -> bool {
    day.saturating_add(3).rem_euclid(7) < 5
}

impl WorklogForm {
    pub fn new(today: i64) -> Self {
        Self {
            duration: String::new(),
            comment: String::new(),
            days: BTreeSet::new(),
            monday: monday_of(today),
        }
    }

    /// The per-day duration, when the text is a valid one.
    pub fn seconds(&self) -> Option<u64> {
        parse_duration(&self.duration)
    }

    /// Whether the submit button is enabled: a duration and at least one day.
    pub fn ready(&self) -> bool {
        self.seconds().is_some() && !self.days.is_empty()
    }

    /// Future days and weekends cannot be selected.
    pub fn toggle_day(&mut self, day: i64, today: i64) {
        if day > today || !is_weekday(day) {
            return;
        }
        if !self.days.remove(&day) {
            self.days.insert(day);
        }
    }

    /// Moves the shown week; it never goes past the week of `today`.
    pub fn shift_week(&mut self, weeks: i64, today: i64) {
        let monday = self.monday.saturating_add(7 * weeks);
        if monday <= monday_of(today) {
            self.monday = monday;
        }
    }

    /// `Apontar 1h × 2 dias (2h)`.
    pub fn submit_label(&self) -> String {
        let each = self.seconds().unwrap_or(0);
        let count = self.days.len();
        let total = each.saturating_mul(count as u64);
        format!(
            "Apontar {} × {} ({})",
            format_duration(each),
            days_text(count),
            format_duration(total)
        )
    }
}

/// `1 dia`, `3 dias`.
pub fn days_text(count: usize) -> String {
    match count {
        1 => "1 dia".to_owned(),
        n => format!("{n} dias"),
    }
}
