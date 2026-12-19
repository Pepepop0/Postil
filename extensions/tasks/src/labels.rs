//! Portuguese labels for dates, deadlines and timestamps.

use crate::date::{Date, Hm, Local};

const MONTHS: [&str; 12] = [
    "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
];
/// Indexed by weekday, 1 = Sunday.
const WEEKDAYS: [&str; 7] = [
    "domingo", "segunda", "terça", "quarta", "quinta", "sexta", "sábado",
];
const SHORT_WEEKDAYS: [&str; 7] = ["dom", "seg", "ter", "qua", "qui", "sex", "sáb"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueKind {
    Overdue,
    Today,
    Tomorrow,
    ThisWeek,
    Later,
}

fn weekday_name(names: &[&'static str; 7], date: Date) -> &'static str {
    let index = usize::try_from(date.weekday() - 1).unwrap_or(0);
    names[index]
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn day_month(date: Date) -> String {
    let index = usize::try_from(date.month() - 1).unwrap_or(0);
    format!("{} {}", date.day_of_month(), MONTHS[index])
}

/// How urgent a deadline is. Today with a time already gone counts as overdue.
pub fn due_kind(date: Date, time: Option<Hm>, local: Local) -> DueKind {
    let today = local.today();
    match date.since(today) {
        ..0 => DueKind::Overdue,
        0 if time.is_some_and(|time| time < local.time_now()) => DueKind::Overdue,
        0 => DueKind::Today,
        1 => DueKind::Tomorrow,
        2..7 => DueKind::ThisWeek,
        _ => DueKind::Later,
    }
}

/// `Hoje`, `Amanhã`, `Ontem`, `Sexta`, `3 nov`, `3 nov 2027`, with ` · HH:MM` when there is a time.
pub fn date_label(date: Date, time: Option<Hm>, local: Local) -> String {
    let today = local.today();
    let text = match date.since(today) {
        0 => "Hoje".to_owned(),
        1 => "Amanhã".to_owned(),
        -1 => "Ontem".to_owned(),
        2..7 => capitalized(weekday_name(&WEEKDAYS, date)),
        _ if date.year() == today.year() => day_month(date),
        _ => format!("{} {}", day_month(date), date.year()),
    };
    match time {
        Some(time) => format!("{text} · {time}"),
        None => text,
    }
}

/// Group heading: `Hoje · ter 27 out`, `Amanhã · ...`, otherwise `Sexta · 3 nov`.
pub fn group_header(date: Date, local: Local) -> String {
    let short = format!(
        "{} {}",
        weekday_name(&SHORT_WEEKDAYS, date),
        day_month(date)
    );
    match date.since(local.today()) {
        0 => format!("Hoje · {short}"),
        1 => format!("Amanhã · {short}"),
        _ => format!(
            "{} · {}",
            capitalized(weekday_name(&WEEKDAYS, date)),
            day_month(date)
        ),
    }
}

/// `agora`, `há 5 min`, `há 3 h`, `ontem`, `há 4 dias`, then the date.
pub fn relative(then: u64, local: Local) -> String {
    let age = local.now.saturating_sub(then);
    if age < 60 {
        return "agora".to_owned();
    }
    if age < 3600 {
        return format!("há {} min", age / 60);
    }
    let day = local.day_of(then);
    match local.today().since(day) {
        0 => format!("há {} h", age / 3600),
        1 => "ontem".to_owned(),
        2..7 => format!("há {} dias", local.today().since(day)),
        _ if day.year() == local.today().year() => day_month(day),
        _ => format!("{} {}", day_month(day), day.year()),
    }
}
