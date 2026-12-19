//! The five views, their groups, counters and the date labels.

mod common;

use common::{OFFSET, at};
use tasks::date::{Date, Hm, Local};
use tasks::labels::{DueKind, date_label, due_kind, group_header, relative};
use tasks::task::{Repeat, Task};
use tasks::views::{Options, View, build, due_count, late_count, pending_count};

fn now() -> Local {
    Local {
        now: at("2026-11-30", "10:00"),
        offset: OFFSET,
    }
}

fn date(text: &str) -> Date {
    Date::try_from(text.to_owned()).expect("date")
}

fn time(text: &str) -> Hm {
    Hm::try_from(text.to_owned()).expect("time")
}

fn task(id: &str, day: Option<&str>, at_time: Option<&str>) -> Task {
    let mut task = Task::new(id.to_owned(), id.to_owned(), 100);
    task.date = day.map(date);
    task.time = at_time.map(time);
    task
}

fn finished(id: &str, when: &str) -> Task {
    let mut task = task(id, None, None);
    task.done = true;
    task.done_at = Some(at(when, "09:00"));
    task
}

fn sample() -> Vec<Task> {
    let mut weekly = task("late-weekly", Some("2026-11-25"), None);
    weekly.repeat = Some(Repeat::Weekly);
    let mut pulled = task("pulled-daily", Some("2026-11-20"), None);
    pulled.repeat = Some(Repeat::Daily);
    let mut multi = task("multi", Some("2026-11-30"), Some("09:00"));
    multi.reminders = vec![time("09:00"), time("14:00")];
    let mut event = task("old-event", Some("2026-11-29"), None);
    event.event = true;
    vec![
        task("late", Some("2026-11-25"), None),
        weekly,
        pulled,
        task("morning", Some("2026-11-30"), Some("08:00")),
        task("noon", Some("2026-11-30"), Some("12:00")),
        multi,
        task("evening", Some("2026-11-30"), Some("18:00")),
        task("no-time", Some("2026-11-30"), None),
        task("tomorrow", Some("2026-12-01"), Some("15:00")),
        task("friday", Some("2026-12-04"), None),
        task("sunday", Some("2026-12-20"), None),
        task("undated", None, None),
        finished("done-today", "2026-11-30"),
        finished("done-yesterday", "2026-11-29"),
        event,
    ]
}

/// `(group title, task ids)` of a view.
fn groups(tasks: &[Task], view: View, completed_in_today: bool) -> Vec<(String, Vec<String>)> {
    let options = Options { completed_in_today };
    build(tasks, view, now(), options)
        .into_iter()
        .map(|group| {
            let ids = group.tasks.iter().map(|task| task.id.clone()).collect();
            (group.title, ids)
        })
        .collect()
}

fn expect(groups: Vec<(String, Vec<String>)>, expected: &[(&str, &[&str])]) {
    let expected: Vec<(String, Vec<String>)> = expected
        .iter()
        .map(|(title, ids)| {
            (
                (*title).to_owned(),
                ids.iter().map(|id| (*id).to_owned()).collect(),
            )
        })
        .collect();
    assert_eq!(groups, expected);
}

#[test]
fn views_today_agenda_soon_all_done() {
    let tasks = sample();
    expect(
        groups(&tasks, View::Today, true),
        &[
            ("Atrasadas", &["late", "late-weekly"]),
            (
                "Hoje",
                &[
                    "morning",
                    "multi",
                    "noon",
                    "evening",
                    "pulled-daily",
                    "no-time",
                ],
            ),
            ("Concluídas hoje", &["done-today"]),
        ],
    );
    let without_done = groups(&tasks, View::Today, false);
    assert!(
        without_done
            .iter()
            .all(|(title, _)| title != "Concluídas hoje")
    );

    expect(
        groups(&tasks, View::Agenda, true),
        &[
            ("12:00", &["noon"]),
            ("14:00", &["multi"]),
            ("18:00", &["evening"]),
            ("Já passou", &["morning"]),
        ],
    );
    expect(
        groups(&tasks, View::Soon, true),
        &[
            ("Amanhã · ter 1 dez", &["tomorrow"]),
            ("Sexta · 4 dez", &["friday"]),
            ("Domingo · 20 dez", &["sunday"]),
        ],
    );
    expect(
        groups(&tasks, View::All, true),
        &[
            ("Atrasadas", &["late", "late-weekly"]),
            (
                "Hoje",
                &[
                    "morning",
                    "multi",
                    "noon",
                    "evening",
                    "pulled-daily",
                    "no-time",
                ],
            ),
            ("Próximos dias", &["tomorrow", "friday", "sunday"]),
            ("Sem data", &["undated"]),
        ],
    );
    expect(
        groups(&tasks, View::Done, true),
        &[
            ("Concluídas", &["done-today", "done-yesterday"]),
            ("Eventos passados", &["old-event"]),
        ],
    );
}

#[test]
fn counters_count_due_and_pending() {
    let tasks = sample();
    let today = now().today();
    assert_eq!(due_count(&tasks, today), 8);
    assert_eq!(late_count(&tasks, today), 2);
    assert_eq!(pending_count(&tasks, today), 12);
}

#[test]
fn agenda_uses_the_next_time_still_ahead() {
    let tasks = sample();
    let later = Local {
        now: at("2026-11-30", "14:30"),
        offset: OFFSET,
    };
    let options = Options {
        completed_in_today: true,
    };
    let titles: Vec<String> = build(&tasks, View::Agenda, later, options)
        .into_iter()
        .map(|group| group.title)
        .collect();
    assert_eq!(titles, ["18:00", "Já passou"]);
}

#[test]
fn labels_follow_the_old_app() {
    let local = now();
    let label = |day: &str, at_time: Option<&str>| date_label(date(day), at_time.map(time), local);
    assert_eq!(label("2026-11-30", None), "Hoje");
    assert_eq!(label("2026-11-30", Some("15:00")), "Hoje · 15:00");
    assert_eq!(label("2026-12-01", None), "Amanhã");
    assert_eq!(label("2026-11-29", None), "Ontem");
    assert_eq!(label("2026-12-02", None), "Quarta");
    assert_eq!(label("2026-12-06", None), "Domingo");
    assert_eq!(label("2026-12-07", None), "7 dez");
    assert_eq!(label("2026-11-20", None), "20 nov");
    assert_eq!(label("2027-11-03", Some("08:30")), "3 nov 2027 · 08:30");

    assert_eq!(group_header(date("2026-11-30"), local), "Hoje · seg 30 nov");
    assert_eq!(
        group_header(date("2026-12-01"), local),
        "Amanhã · ter 1 dez"
    );
    assert_eq!(group_header(date("2026-12-04"), local), "Sexta · 4 dez");
}

#[test]
fn due_kinds() {
    let local = now();
    let kind = |day: &str, at_time: Option<&str>| due_kind(date(day), at_time.map(time), local);
    assert_eq!(kind("2026-11-29", None), DueKind::Overdue);
    assert_eq!(kind("2026-11-30", Some("09:59")), DueKind::Overdue);
    assert_eq!(kind("2026-11-30", Some("10:00")), DueKind::Today);
    assert_eq!(kind("2026-11-30", None), DueKind::Today);
    assert_eq!(kind("2026-12-01", None), DueKind::Tomorrow);
    assert_eq!(kind("2026-12-06", None), DueKind::ThisWeek);
    assert_eq!(kind("2026-12-07", None), DueKind::Later);
}

#[test]
fn relative_times() {
    let local = now();
    let ago = |secs: u64| relative(local.now - secs, local);
    assert_eq!(ago(30), "agora");
    assert_eq!(ago(5 * 60), "há 5 min");
    assert_eq!(ago(3 * 3600), "há 3 h");
    assert_eq!(relative(at("2026-11-29", "20:00"), local), "ontem");
    assert_eq!(relative(at("2026-11-26", "20:00"), local), "há 4 dias");
    assert_eq!(relative(at("2026-11-20", "20:00"), local), "20 nov");
    assert_eq!(relative(at("2025-11-20", "20:00"), local), "20 nov 2025");
}
