mod common;

use common::{Harness, active, buttons_rows, headings, items, labels, metric, texts};
use postil_sdk::Component;

fn week_harness() -> Harness {
    let mut h = Harness::new();
    h.file("worklogDate%20%3E%3D%20%22", "week_search.json");
    h
}

#[test]
fn weekly_timesheet_totals_goal_and_navigation() {
    let mut h = week_harness();
    h.init();
    let card = h.action("hours");

    let search = h.urls_containing("worklogAuthor")[0].clone();
    assert!(search.contains("worklogAuthor%20%3D%20currentUser%28%29%20AND%20worklogDate%20%3E%3D%20%222025-11-03%22%20AND%20worklogDate%20%3C%3D%20%222025-11-09%22"));
    assert_eq!(h.urls_containing("/myself").len(), 1);
    let rows = buttons_rows(&card);
    assert_eq!(active(&rows[0]), ["Horas"]);
    assert_eq!(
        labels(&rows[1]),
        ["Semana anterior", "Esta semana", "Próxima"]
    );
    assert_eq!(active(&rows[1]), ["Esta semana"]);
    assert_eq!(texts(&card)[0], "Semana de 3 nov a 9 nov");
    let week = metric(&card);
    assert_eq!(
        (week.label.as_str(), week.value.as_str()),
        ("Semana", "2h 30m / 40h")
    );

    // Monday has two of my worklogs (the boss's one is ignored); no weekend entries.
    assert_eq!(headings(&card)[0], "Seg 3 nov · 2h 30m / 8h");
    assert_eq!(headings(&card).len(), 5);
    let monday = items(&card, 0);
    assert_eq!(monday.len(), 2);
    assert_eq!(
        (monday[0].subtitle.as_deref(), monday[0].meta.as_deref()),
        (Some("DEMO-22"), Some("1h"))
    );
    assert_eq!(
        (monday[1].subtitle.as_deref(), monday[1].meta.as_deref()),
        (Some("DEMO-1"), Some("1h 30m"))
    );
    assert_eq!(monday[0].id, "DEMO-22#4");
    assert_eq!(texts(&card)[1], "Faltam 5h 30m");
    assert_eq!(
        texts(&card).len(),
        2,
        "only past or current weekdays under the goal get a hint"
    );
}

#[test]
fn previous_week_lists_weekdays_with_missing_hours() {
    let mut h = week_harness();
    h.init();
    h.action("hours");
    let card = h.action("week-previous");
    let search = h.urls_containing("worklogAuthor").pop().unwrap();
    assert!(search.contains("%222025-10-27%22%20AND%20worklogDate%20%3C%3D%20%222025-11-02%22"));
    assert_eq!(active(&buttons_rows(&card)[1]), Vec::<String>::new());
    assert_eq!(texts(&card)[0], "Semana de 27 out a 2 nov");
    assert_eq!(metric(&card).value, "2h 30m / 40h");
    assert_eq!(
        headings(&card),
        [
            "Seg 27 out · 0m / 8h",
            "Ter 28 out · 0m / 8h",
            "Qua 29 out · 0m / 8h",
            "Qui 30 out · 30m / 8h",
            "Sex 31 out · 0m / 8h",
            "Sáb 1 nov · 2h"
        ]
    );
    assert_eq!(
        texts(&card)
            .iter()
            .filter(|t| t.starts_with("Faltam"))
            .count(),
        5
    );
    assert!(texts(&card).contains(&"Faltam 7h 30m".to_owned()));
    assert_eq!(items(&card, 5)[0].meta.as_deref(), Some("2h"));
}

#[test]
fn week_navigation_stays_on_requested_weeks() {
    let mut h = week_harness();
    h.init();
    h.action("hours");
    h.action("week-previous");
    let card = h.action("week-next");
    assert_eq!(texts(&card)[0], "Semana de 3 nov a 9 nov");
    let card = h.action("week-next");
    assert_eq!(texts(&card)[0], "Semana de 10 nov a 16 nov");
    assert!(
        texts(&card).iter().all(|t| !t.starts_with("Faltam")),
        "future days are not nagged"
    );
    let card = h.action("week-this");
    assert_eq!(active(&buttons_rows(&card)[1]), ["Esta semana"]);
    assert_eq!(
        h.urls_containing("/myself").len(),
        1,
        "account id is fetched once"
    );
}

#[test]
fn daily_goal_comes_from_config() {
    let mut h = week_harness();
    h.init_with(&[("daily_hours", "6.5")]);
    let card = h.action("hours");
    assert_eq!(headings(&card)[0], "Seg 3 nov · 2h 30m / 6h 30m");
    assert_eq!(metric(&card).value, "2h 30m / 32h 30m");

    let mut h = week_harness();
    let error = h.try_init(&[("daily_hours", "0")]).unwrap_err();
    assert!(error.starts_with("config key daily_hours"), "{error}");
}

#[test]
fn timesheet_uses_the_utc_offset_to_place_days() {
    let mut h = week_harness();
    // 09:00Z on Monday is 06:00 local at -03:00 (same day); 13:00Z too. Shift to +14:00: next day.
    h.init_with(&[("host.utc_offset_secs", "50400")]);
    let card = h.action("hours");
    assert_eq!(headings(&card)[0].split(" · ").next(), Some("Seg 3 nov"));
    // DEMO-1 09:00Z -> 23:00 Monday local; DEMO-22 13:00Z -> 03:00 Tuesday local.
    assert_eq!(headings(&card)[0], "Seg 3 nov · 1h 30m / 8h");
    assert_eq!(headings(&card)[1], "Ter 4 nov · 1h / 8h");
}

#[test]
fn timesheet_errors_keep_the_last_week_with_an_error_line() {
    let mut h = week_harness();
    h.init();
    let good = h.action("hours");
    h.route("worklogDate%20%3E%3D%20%22", 500, "{}");
    let card = h.action("week-previous");
    assert_eq!(texts(&card)[0], "Semana de 3 nov a 9 nov");
    assert_eq!(card.body.len(), good.body.len() + 1);
    let Some(Component::Text(error)) = card.body.last() else {
        panic!("error line last");
    };
    assert_eq!(error, "Erro: search: 500: unexpected response from Jira");
}

#[test]
fn timesheet_rows_open_the_issue_detail_and_back_returns_to_the_timesheet() {
    let mut h = week_harness();
    h.init();
    h.action("hours");
    let card = h.click("DEMO-1#1");
    assert_eq!(
        headings(&card),
        ["DEMO-1 Fix the login page", "Apontar horas"]
    );
    let card = h.action("back");
    assert_eq!(metric(&card).label, "Semana");
}
