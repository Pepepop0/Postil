//! Date rules: effective date, repetition, completion, past events and ordering.

mod common;

use common::{OFFSET, at};
use tasks::date::{Date, Hm, Local};
use tasks::repeat::{next_after, repeats_on, start_date};
use tasks::task::{Repeat, Task};

fn local(date: &str, time: &str) -> Local {
    Local {
        now: at(date, time),
        offset: OFFSET,
    }
}

/// Monday 2026-11-30, 10:00.
fn monday() -> Local {
    local("2026-11-30", "10:00")
}

fn date(text: &str) -> Date {
    Date::try_from(text.to_owned()).expect("date")
}

fn time(text: &str) -> Hm {
    Hm::try_from(text.to_owned()).expect("time")
}

fn task(id: &str, date_text: Option<&str>, repeat: Option<Repeat>) -> Task {
    let mut task = Task::new(id.to_owned(), id.to_owned(), 100);
    task.date = date_text.map(date);
    task.repeat = repeat;
    task
}

#[test]
fn effective_date_pulls_overdue_repeat_to_today() {
    let today = monday().today();
    let pulled = [
        task("daily", Some("2026-11-25"), Some(Repeat::Daily)),
        task("weekdays", Some("2026-11-26"), Some(Repeat::Weekdays)),
        task("weekly", Some("2026-11-16"), Some(Repeat::Weekly)),
        task("monthly", Some("2026-10-30"), Some(Repeat::Monthly)),
    ];
    for task in pulled {
        assert_eq!(task.effective_date(today), Some(today), "{}", task.id);
    }
    // Today is not one of their days, so they stay overdue.
    let stays = [
        task("weekly", Some("2026-11-25"), Some(Repeat::Weekly)),
        task("monthly", Some("2026-11-15"), Some(Repeat::Monthly)),
        task("plain", Some("2026-11-25"), None),
    ];
    for task in stays {
        assert_eq!(task.effective_date(today), task.date, "{}", task.id);
    }
    // Future and dateless tasks are untouched.
    let future = task("future", Some("2026-12-02"), Some(Repeat::Daily));
    assert_eq!(future.effective_date(today), Some(date("2026-12-02")));
    assert_eq!(task("none", None, None).effective_date(today), None);
    // A weekday task overdue on a Saturday is not pulled to the weekend.
    let saturday = local("2026-12-05", "10:00").today();
    let weekdays = task("weekdays", Some("2026-11-26"), Some(Repeat::Weekdays));
    assert_eq!(weekdays.effective_date(saturday), weekdays.date);
}

#[test]
fn repeat_next_occurrence_daily_weekdays_weekly_monthly() {
    let daily = task("d", Some("2026-11-30"), Some(Repeat::Daily));
    assert_eq!(next_after(&daily, date("2026-11-30")), date("2026-12-01"));
    assert!(repeats_on(&daily, date("2026-12-01")));
    assert!(
        !repeats_on(&daily, date("2026-11-29")),
        "never before the base date"
    );

    let weekdays = task("u", Some("2026-11-30"), Some(Repeat::Weekdays));
    assert_eq!(
        next_after(&weekdays, date("2026-12-04")),
        date("2026-12-07")
    );
    assert!(repeats_on(&weekdays, date("2026-12-04")));
    assert!(!repeats_on(&weekdays, date("2026-12-05")));
    assert!(!repeats_on(&weekdays, date("2026-12-06")));

    let weekly = task("w", Some("2026-11-30"), Some(Repeat::Weekly));
    assert_eq!(next_after(&weekly, date("2026-11-30")), date("2026-12-07"));
    assert!(repeats_on(&weekly, date("2026-12-07")));
    assert!(!repeats_on(&weekly, date("2026-12-08")));

    let monthly = task("m", Some("2026-11-15"), Some(Repeat::Monthly));
    assert_eq!(next_after(&monthly, date("2026-11-15")), date("2026-12-15"));
    assert!(repeats_on(&monthly, date("2026-12-15")));
    assert!(!repeats_on(&monthly, date("2026-12-16")));

    assert!(!repeats_on(
        &task("p", Some("2026-11-30"), None),
        date("2026-12-01")
    ));
}

#[test]
fn repeat_without_date_starts_today_when_it_recurs_today() {
    let weekdays = task("u", None, Some(Repeat::Weekdays));
    assert_eq!(start_date(&weekdays, monday().today()), date("2026-11-30"));
    let saturday = local("2026-12-05", "10:00").today();
    assert_eq!(start_date(&weekdays, saturday), date("2026-12-07"));
}

#[test]
fn monthly_day_31_skips_short_months() {
    let monthly = task("m", Some("2026-01-31"), Some(Repeat::Monthly));
    assert_eq!(next_after(&monthly, date("2026-01-31")), date("2026-03-31"));
    assert_eq!(next_after(&monthly, date("2026-03-31")), date("2026-05-31"));
    assert_eq!(next_after(&monthly, date("2026-05-31")), date("2026-07-31"));
    assert!(!repeats_on(&monthly, date("2026-02-28")));
    assert!(!repeats_on(&monthly, date("2026-04-30")));
}

#[test]
fn completing_repeat_moves_to_next_date() {
    let now = monday();
    let mut weekdays = task("u", Some("2026-12-04"), Some(Repeat::Weekdays));
    assert_eq!(weekdays.complete(now), Some(date("2026-12-07")));
    assert_eq!(weekdays.date, Some(date("2026-12-07")));
    assert!(!weekdays.done && weekdays.done_at.is_none());

    // Overdue repeat pulled to today: the next date is counted from today.
    let mut overdue = task("w", Some("2026-11-16"), Some(Repeat::Weekly));
    assert_eq!(overdue.complete(now), Some(date("2026-12-07")));
    let mut daily = task("d", Some("2026-11-20"), Some(Repeat::Daily));
    assert_eq!(daily.complete(now), Some(date("2026-12-01")));

    // Due today: moves past today.
    let mut today = task("t", Some("2026-11-30"), Some(Repeat::Daily));
    assert_eq!(today.complete(now), Some(date("2026-12-01")));

    let mut plain = task("p", Some("2026-11-30"), None);
    assert_eq!(plain.complete(now), None);
    assert!(plain.done);
    assert_eq!(plain.done_at, Some(now.now));
    plain.reopen();
    assert!(!plain.done && plain.done_at.is_none());
}

#[test]
fn past_event_without_repeat_leaves_pending() {
    let today = monday().today();
    let mut event = task("e", Some("2026-11-29"), None);
    event.event = true;
    assert!(event.is_past_event(today));
    assert!(!event.is_pending(today));

    let mut today_event = task("e", Some("2026-11-30"), None);
    today_event.event = true;
    assert!(today_event.is_pending(today));

    let mut repeating = task("e", Some("2026-11-29"), Some(Repeat::Daily));
    repeating.event = true;
    assert!(repeating.is_pending(today));

    let plain = task("p", Some("2026-11-29"), None);
    assert!(
        plain.is_pending(today),
        "an overdue plain task stays pending"
    );

    let mut dateless = task("e", None, None);
    dateless.event = true;
    assert!(dateless.is_pending(today));
}

#[test]
fn ordering_by_date_time_priority_created() {
    let today = monday().today();
    let make = |id: &str, date_text: Option<&str>, at: Option<&str>, priority: u8, created: u64| {
        let mut task = task(id, date_text, None);
        task.time = at.map(time);
        task.priority = priority;
        task.created = created;
        task
    };
    let mut tasks = [
        make("dateless", None, None, 1, 1),
        make("later-day", Some("2026-12-02"), Some("08:00"), 1, 1),
        make("p3", Some("2026-12-01"), Some("09:00"), 3, 1),
        make("p1-newer", Some("2026-12-01"), Some("09:00"), 1, 20),
        make("p1-older", Some("2026-12-01"), Some("09:00"), 1, 10),
        make("early", Some("2026-12-01"), Some("08:00"), 4, 1),
        make("no-time", Some("2026-12-01"), None, 1, 1),
        make("overdue", Some("2026-11-20"), None, 4, 1),
    ];
    tasks.sort_by_key(|task| task.sort_key(today));
    let order: Vec<&str> = tasks.iter().map(|task| task.id.as_str()).collect();
    assert_eq!(
        order,
        [
            "overdue",
            "early",
            "p1-older",
            "p1-newer",
            "p3",
            "no-time",
            "later-day",
            "dateless"
        ]
    );
}

#[test]
fn times_merge_time_and_reminders_without_repeats() {
    let mut task = task("t", Some("2026-11-30"), None);
    task.time = Some(time("12:00"));
    task.reminders = vec![time("12:00"), time("08:30")];
    assert_eq!(task.times(), [time("08:30"), time("12:00")]);
}

#[test]
fn task_file_round_trips_through_json() {
    let mut original = task("t", Some("2026-11-30"), Some(Repeat::Weekdays));
    original.time = Some(time("07:05"));
    original.reminders = vec![time("07:05"), time("18:00")];
    original.color = Some("azul".to_owned());
    original.description = "um\ndois".to_owned();
    let json = serde_json::to_value(&original).expect("serialize");
    assert_eq!(json["date"], "2026-11-30");
    assert_eq!(json["time"], "07:05");
    assert_eq!(json["repeat"], "uteis");
    let back: Task = serde_json::from_value(json).expect("deserialize");
    assert_eq!(back, original);
}
