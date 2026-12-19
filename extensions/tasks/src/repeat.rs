//! Repetition rules: which days a repeating task falls on and what comes next.

use crate::date::Date;
use crate::task::{Repeat, Task};

const SEARCH_DAYS: i64 = 400;
const MONDAY: u32 = 2;
const FRIDAY: u32 = 6;

/// Whether the task recurs on `day`. Never before its base date; without one the base is `day`.
pub fn repeats_on(task: &Task, day: Date) -> bool {
    let Some(repeat) = task.repeat else {
        return false;
    };
    let base = task.date.unwrap_or(day);
    if day < base {
        return false;
    }
    match repeat {
        Repeat::Daily => true,
        Repeat::Weekdays => (MONDAY..=FRIDAY).contains(&day.weekday()),
        Repeat::Weekly => day.weekday() == base.weekday(),
        Repeat::Monthly => day.day_of_month() == base.day_of_month(),
    }
}

/// The first recurrence after `from`, searching 400 days; falls back to the next day.
pub fn next_after(task: &Task, from: Date) -> Date {
    (1..=SEARCH_DAYS)
        .map(|ahead| from.plus_days(ahead))
        .find(|day| repeats_on(task, *day))
        .unwrap_or_else(|| from.plus_days(1))
}

/// First date of a repeating task created without one: today if it recurs today, else the next.
pub fn start_date(task: &Task, today: Date) -> Date {
    if repeats_on(task, today) {
        return today;
    }
    next_after(task, today)
}
