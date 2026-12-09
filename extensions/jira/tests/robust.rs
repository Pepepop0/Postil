mod common;

use common::{Harness, active, chips, headings, items, last_text, markdown, metric, texts};
use jira::time::format_duration;
use postil_sdk::Event;
use serde_json::{Value, json};

fn week_harness() -> Harness {
    let mut h = Harness::new();
    h.file("worklogDate%20%3E%3D%20%22", "week_search.json");
    h
}

fn issues_page(range: std::ops::RangeInclusive<u32>, token: &str) -> String {
    let issues: Vec<Value> = range
        .map(|n| json!({"key": format!("DEMO-{n}"), "fields": {"summary": "x"}}))
        .collect();
    json!({"issues": issues, "nextPageToken": token, "isLast": false}).to_string()
}

#[test]
fn automatic_refresh_skips_the_timesheet_but_not_list_or_detail() {
    let mut h = week_harness();
    h.init();
    h.action("hours");
    let before = h.request_count();
    let card = h.send(Event::Refresh);
    assert_eq!(
        h.request_count(),
        before,
        "no requests from the periodic refresh"
    );
    assert_eq!(metric(&card).label, "Semana");
    h.action("refresh");
    assert!(
        h.request_count() > before,
        "the Atualizar button still reloads"
    );

    h.action("filter-open");
    let before = h.request_count();
    h.send(Event::Refresh);
    assert_eq!(h.request_count(), before + 1);
    h.click("DEMO-1");
    let before = h.request_count();
    h.send(Event::Refresh);
    assert_eq!(h.request_count(), before + 3);
}

#[test]
fn config_problem_persists_on_refresh_and_blocks_loading() {
    let mut h = Harness::new();
    let first = h.try_init(&[("board", "nope")]).unwrap_err();
    assert!(first.starts_with("config key board must be"));
    assert_eq!(h.app.update(Event::Refresh).unwrap_err(), first);
    assert_eq!(
        h.app
            .update(Event::Action("filter-done".into()))
            .unwrap_err(),
        first
    );
    assert_eq!(h.request_count(), 0, "nothing loads with a partial config");

    let error = h.try_init(&[("daily_hours", "abc")]).unwrap_err();
    assert!(error.starts_with("config key daily_hours"));
    assert_eq!(h.app.update(Event::Refresh).unwrap_err(), error);
    h.init();
    assert!(h.app.update(Event::Refresh).is_ok());
}

#[test]
fn kanban_board_without_sprints_falls_back_with_a_notice() {
    let mut h = Harness::new();
    h.route("/board/7/sprint", 400, "{}");
    h.init_with(&[("board", "7")]);
    let card = h.action("filter-sprint");
    assert!(h.last_url().contains("/rest/api/3/search/jql?jql=assignee%20%3D%20currentUser%28%29%20AND%20sprint%20in%20openSprints%28%29"));
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Quadro sem sprints: usando openSprints()")
    );
    assert!(headings(&card).is_empty());
    assert_eq!(active(&chips(&card)), ["Minha sprint"]);

    h.file("/search/jql", "search_page1.json");
    h.action("filter-sprint");
    let agile = h.urls_containing("/rest/agile/").len();
    let card = h.action("load-more");
    assert!(h.last_url().contains("nextPageToken="));
    assert_eq!(
        h.urls_containing("/rest/agile/").len(),
        agile,
        "load-more stays on search"
    );
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Quadro sem sprints: usando openSprints()")
    );

    let card = h.action("filter-open");
    assert_ne!(
        last_text(&card).as_deref(),
        Some("Quadro sem sprints: usando openSprints()")
    );

    h.route("/board/7/sprint", 500, "{}");
    let card = h.action("filter-sprint");
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Erro: board sprints: 500: unexpected response from Jira")
    );
}

#[test]
fn timesheet_keeps_fetched_issues_when_a_worklog_request_fails() {
    let mut h = week_harness();
    h.init();
    h.route("/issue/DEMO-22/worklog", 429, "{}");
    let card = h.action("hours");
    let note =
        "Parcial: worklog DEMO-22: 429: rate limited, try again later (1 de 2 issues falharam)";
    assert_eq!(last_text(&card).as_deref(), Some(note));
    assert_eq!(items(&card, 0).len(), 1);
    assert_eq!(metric(&card).value, "1h 30m / 40h (parcial)");

    h.file("/issue/DEMO-22/worklog", "worklog_demo22.json");
    let card = h.action("refresh");
    assert_eq!(metric(&card).value, "2h 30m / 40h");
    assert!(texts(&card).iter().all(|t| !t.starts_with("Parcial")));
}

#[test]
fn timesheet_counts_rejected_issue_keys() {
    let mut h = week_harness();
    h.init();
    let page = json!({"issues": [{"key": "bad/key", "fields": {}}, {"key": "DEMO-1", "fields": {}}], "isLast": true});
    h.route("worklogDate%20%3E%3D%20%22", 200, &page.to_string());
    let card = h.action("hours");
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Parcial: search: invalid issue key bad/key (1 de 2 issues falharam)")
    );
}

#[test]
fn timesheet_pages_the_search_up_to_the_cap_and_flags_partial() {
    let mut h = week_harness();
    h.init();
    h.route(
        "worklogDate%20%3E%3D%20%22",
        200,
        &issues_page(1..=30, "p2"),
    );
    h.route("nextPageToken=p2", 200, &issues_page(31..=60, "p3"));
    h.route("/worklog", 200, r#"{"worklogs": []}"#);
    let card = h.action("hours");
    let searches: Vec<String> = h.urls_containing("worklogAuthor");
    assert_eq!(searches.len(), 2);
    assert!(
        searches[1].contains("&maxResults=20&nextPageToken=p2"),
        "{}",
        searches[1]
    );
    assert_eq!(
        h.urls_containing("/worklog?").len(),
        50,
        "capped at 50 issues"
    );
    let note = "Resultado parcial: mais de 50 issues na semana; só as primeiras foram lidas";
    assert_eq!(last_text(&card).as_deref(), Some(note));
    assert!(metric(&card).value.ends_with("(parcial)"));
}

#[test]
fn timesheet_flags_truncated_worklog_lists() {
    let mut h = week_harness();
    h.init();
    let mut body: Value = serde_json::from_str(&common::fixture("worklog_demo1.json")).unwrap();
    body["total"] = json!(2000);
    h.route("/issue/DEMO-1/worklog", 200, &body.to_string());
    let card = h.action("hours");
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Resultado parcial: apontamentos truncados em DEMO-1")
    );
    assert!(metric(&card).value.ends_with("(parcial)"));

    let card = {
        h.click("DEMO-1");
        h.action("refresh")
    };
    assert!(markdown(&card).contains("**Total:** 3h (parcial: 3 de 2000 apontamentos)"));
}

#[test]
fn hostile_durations_do_not_panic_in_detail_or_timesheet() {
    let huge = json!({"worklogs": [
        {"id": "1", "author": {"displayName": "Demo Me", "accountId": "acc-me"}, "timeSpentSeconds": u64::MAX, "started": "2025-11-03T09:00:00.000+0000"},
        {"id": "2", "author": {"displayName": "Demo Me", "accountId": "acc-me"}, "timeSpentSeconds": u64::MAX, "started": "2025-11-03T10:00:00.000+0000"}
    ]})
    .to_string();
    let mut h = week_harness();
    h.init();
    h.route("/issue/DEMO-1/worklog", 200, &huge);
    h.route("/issue/DEMO-22/worklog", 200, &huge);
    let expected = format_duration(u64::MAX);
    let card = h.action("hours");
    assert!(metric(&card).value.starts_with(&expected));
    assert!(headings(&card)[0].contains(&expected));
    let card = h.click("DEMO-1");
    assert!(markdown(&card).contains(&format!("**Total:** {expected}")));
}
