//! Worklog writing: the duration parser, the form, quick logs and the notices.

mod common;

use common::{BASE, Harness, body_buttons, button_by_id, day_id, input_value, notice, start};
use jira::duration::parse_duration;
use jira::time::parse_timestamp;
use postil_sdk::Card;

const DAY: u64 = 86_400;
const CLOUD: &str = "https://acme.atlassian.net";

fn friday(h: &mut Harness) {
    h.clock.set(start() + 4 * DAY);
}

/// Opens the detail of DEMO-1, with today being Friday.
fn detail(h: &mut Harness) -> Card {
    friday(h);
    h.init();
    h.click("DEMO-1")
}

fn fill(h: &mut Harness, duration: &str, days: &[i64]) -> Card {
    let mut card = h.type_in("wl-duration", duration);
    for day in days {
        card = h.action(&day_id(*day));
    }
    card
}

#[test]
fn duration_parser_accepts_all_forms() {
    let cases = [
        ("1h30", 5400),
        ("1h 30m", 5400),
        ("1.5h", 5400),
        ("1,5h", 5400),
        ("90m", 5400),
        ("90", 5400),
        ("1:30", 5400),
        ("2d", 16 * 3600),
        ("  45 M ", 2700),
        ("2h", 7200),
        ("0:45", 2700),
    ];
    for (text, secs) in cases {
        assert_eq!(parse_duration(text), Some(secs), "{text}");
    }
    let rejected = [
        "", "0", "0h", "0:00", "abc", "1h30x", "25h", "1:75", "1h1h", "-5", "1.5", "h", "1h 30m 5",
        "1:30:00", "4d",
    ];
    for text in rejected {
        assert_eq!(parse_duration(text), None, "{text}");
    }
}

#[test]
fn worklog_posts_one_per_day_with_started() {
    let mut h = Harness::new();
    friday(&mut h);
    h.init_with(&[("host.utc_offset_secs", "-10800")]);
    h.click("DEMO-1");
    let card = fill(&mut h, "1h30", &[0, 2, 4]);
    let submit = button_by_id(&card, "wl-submit").expect("submit enabled");
    assert_eq!(submit.label, "Apontar 1h 30m × 3 dias (4h 30m)");

    let card = h.action("wl-submit");
    let posts = h.fake.posts.borrow();
    assert_eq!(posts.len(), 3);
    for post in posts.iter() {
        assert_eq!(post.url, format!("{BASE}/rest/api/2/issue/DEMO-1/worklog"));
        assert_eq!(post.body["timeSpentSeconds"], 5400);
        assert!(post.body.get("comment").is_none());
    }
    assert_eq!(posts[0].body["started"], "2025-11-03T09:00:00.000-0300");
    assert_eq!(posts[1].body["started"], "2025-11-05T09:00:00.000-0300");
    // Friday 15:00 UTC is 12:00 local: now - 1h30.
    assert_eq!(posts[2].body["started"], "2025-11-07T10:30:00.000-0300");
    assert_eq!(
        notice(&card).as_deref(),
        Some("Apontado 1h 30m × 3 dias em DEMO-1")
    );
    assert_eq!(input_value(&card, "wl-duration").as_deref(), Some(""));
    assert!(
        body_buttons(&card)
            .iter()
            .all(|b| b.id == "wl-submit" || !b.active)
    );
    assert_eq!(
        h.urls_containing("/issue/DEMO-1?").len(),
        2,
        "detail reloaded"
    );
}

#[test]
fn started_today_is_never_in_the_future() {
    for (offset, secs_into_day) in [
        (0, 30 * 60),
        (0, 15 * 3600),
        (-10_800, 5 * 3600),
        (-10_800, 20 * 3600),
    ] {
        for duration in ["15m", "8h", "1d", "3h"] {
            let mut h = Harness::new();
            let now = start() - 15 * 3600 + secs_into_day;
            h.clock.set(now);
            h.init_with(&[("host.utc_offset_secs", &offset.to_string())]);
            h.click("DEMO-1");
            let today = i64::try_from((now).saturating_add_signed(offset) / DAY).unwrap();
            h.type_in("wl-duration", duration);
            h.action(&format!("wl-day-{today}"));
            h.action("wl-submit");
            let posts = h.fake.posts.borrow();
            assert_eq!(posts.len(), 1, "{duration} at {secs_into_day}");
            let started = posts[0].body["started"].as_str().unwrap();
            let started = parse_timestamp(started).unwrap();
            assert!(started <= now, "{duration}: {started} > {now}");
            let local_start = (today as u64 * DAY).saturating_add_signed(-offset);
            assert!(started >= local_start, "{duration}: before midnight");
        }
    }
}

#[test]
fn worklog_adf_comment_v3_plain_v2() {
    let mut h = Harness::new();
    detail(&mut h);
    fill(&mut h, "1h", &[4]);
    h.type_in("wl-comment", "  fixed the login ");
    h.action("wl-submit");
    let post = &h.fake.posts.borrow()[0];
    assert!(post.url.contains("/rest/api/2/issue/DEMO-1/worklog"));
    assert_eq!(post.body["comment"], "fixed the login");

    let mut h = Harness::new();
    friday(&mut h);
    h.try_init_at(CLOUD, &[]).unwrap();
    h.click("DEMO-1");
    fill(&mut h, "1h", &[4]);
    h.type_in("wl-comment", "fixed the login");
    h.action("wl-submit");
    let post = &h.fake.posts.borrow()[0];
    assert_eq!(post.url, format!("{CLOUD}/rest/api/3/issue/DEMO-1/worklog"));
    assert_eq!(
        post.body["comment"],
        serde_json::json!({
            "type": "doc",
            "version": 1,
            "content": [{"type": "paragraph", "content": [{"type": "text", "text": "fixed the login"}]}],
        })
    );
}

#[test]
fn quick_log_posts_once() {
    let mut h = Harness::new();
    let card = h.init();
    let menu = common::items(&card, 0).remove(0).menu;
    let ids: Vec<_> = menu.iter().map(|entry| entry.id.as_str()).collect();
    assert_eq!(ids, ["log-30", "log-60", "log-120", "timer-start"]);
    let labels: Vec<_> = menu.iter().map(|entry| entry.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Apontar 30 min",
            "Apontar 1 h",
            "Apontar 2 h",
            "Iniciar cronômetro"
        ]
    );

    let card = h.menu("DEMO-1", "log-30");
    let posts = h.fake.posts.borrow();
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].body["timeSpentSeconds"], 1800);
    assert!(posts[0].body.get("comment").is_none());
    let expected = jira::time::Local {
        now: start() - 1800,
        offset: 0,
    }
    .started_text(start() - 1800);
    assert_eq!(posts[0].body["started"], expected);
    assert_eq!(
        notice(&card).as_deref(),
        Some("Apontado 30m × 1 dia em DEMO-1")
    );
}

#[test]
fn second_click_does_not_duplicate() {
    let mut h = Harness::new();
    detail(&mut h);
    fill(&mut h, "1h", &[4]);
    h.action("wl-submit");
    let card = h.action("wl-submit");
    assert_eq!(h.fake.posts.borrow().len(), 1);
    assert!(
        button_by_id(&card, "wl-submit").is_none(),
        "submit is disabled"
    );
}

#[test]
fn retry_posts_only_failed_days() {
    let mut h = Harness::new();
    detail(&mut h);
    fill(&mut h, "1h", &[0, 2]);
    h.reply_post(201, "{}");
    h.reply_post(
        400,
        r#"{"errorMessages":["Worklog is invalid"],"errors":{}}"#,
    );
    let card = h.action("wl-submit");
    assert_eq!(h.fake.posts.borrow().len(), 2);
    assert_eq!(
        notice(&card).as_deref(),
        Some("1 falharam: Worklog is invalid")
    );
    let wednesday = button_by_id(&card, &day_id(2)).unwrap();
    let monday = button_by_id(&card, &day_id(0)).unwrap();
    assert!(wednesday.active && !monday.active);
    assert_eq!(input_value(&card, "wl-duration").as_deref(), Some("1h"));

    let card = h.action("wl-submit");
    let posts = h.fake.posts.borrow();
    assert_eq!(posts.len(), 3);
    assert_eq!(posts[2].body["started"], posts[1].body["started"]);
    assert_eq!(
        notice(&card).as_deref(),
        Some("Apontado 1h × 1 dia em DEMO-1")
    );
}

#[test]
fn partial_failure_reports_count() {
    let mut h = Harness::new();
    detail(&mut h);
    fill(&mut h, "1h", &[0, 1, 2]);
    h.reply_post(201, "{}");
    h.reply_post(400, r#"{"errors":{"started":"bad date"}}"#);
    h.reply_post(403, "");
    let card = h.action("wl-submit");
    assert_eq!(notice(&card).as_deref(), Some("2 falharam: bad date"));
    assert_eq!(
        h.fake.posts.borrow().len(),
        3,
        "failures do not stop the rest"
    );
    assert_eq!(
        h.urls_containing("/issue/DEMO-1?").len(),
        2,
        "success reloads"
    );
}

#[test]
fn notice_never_contains_response_body() {
    let mut h = Harness::new();
    detail(&mut h);
    fill(&mut h, "1h", &[4]);
    h.reply_post(
        500,
        "<html>secret-token-123 Authorization: Basic abc</html>",
    );
    let card = h.action("wl-submit");
    let text = notice(&card).unwrap();
    assert_eq!(text, "1 falharam: 500: unexpected response from Jira");

    fill(&mut h, "1h", &[]);
    h.reply_post(400, r#"{"token":"hidden-value","errorMessages":[]}"#);
    let text = notice(&h.action("wl-submit")).unwrap();
    assert_eq!(text, "1 falharam: 400: invalid request");

    fill(&mut h, "1h", &[]);
    let long = "x".repeat(500);
    h.reply_post(400, &format!(r#"{{"errorMessages":["{long}"]}}"#));
    let text = notice(&h.action("wl-submit")).unwrap();
    assert_eq!(text, format!("1 falharam: {}", "x".repeat(200)));
}

#[test]
fn submit_needs_duration_and_a_day_and_future_days_are_not_offered() {
    let mut h = Harness::new();
    h.init();
    let card = h.click("DEMO-1");
    // Monday is today: only its chip exists, and no later day.
    let days: Vec<_> = body_buttons(&card)
        .into_iter()
        .filter(|b| b.id.starts_with("wl-day-"))
        .collect();
    assert_eq!(days.len(), 1);
    assert!(
        button_by_id(&card, "wl-week-next").is_none(),
        "no way to the future"
    );
    let card = h.action(&day_id(1));
    assert!(body_buttons(&card).iter().all(|b| !b.active));
    let card = h.action(&day_id(0));
    assert!(
        button_by_id(&card, "wl-submit").is_none(),
        "no duration yet"
    );
    let card = h.type_in("wl-duration", "0");
    assert!(
        button_by_id(&card, "wl-submit").is_none(),
        "zero is rejected"
    );
    let card = h.action("wl-dur-1800");
    assert_eq!(input_value(&card, "wl-duration").as_deref(), Some("30m"));
    assert!(button_by_id(&card, "wl-submit").is_some());
    assert!(h.fake.posts.borrow().is_empty());
}

#[test]
fn previous_week_arrow_shows_past_days_and_cancel_clears() {
    let mut h = Harness::new();
    h.init();
    h.click("DEMO-1");
    let card = h.action("wl-week-previous");
    let days = body_buttons(&card)
        .into_iter()
        .filter(|b| b.id.starts_with("wl-day-"));
    assert_eq!(days.count(), 5);
    assert!(button_by_id(&card, "wl-week-next").is_some());
    h.action(&day_id(-7));
    h.type_in("wl-duration", "1h");
    let card = h.action("wl-cancel");
    assert_eq!(input_value(&card, "wl-duration").as_deref(), Some(""));
    h.action("wl-week-next");
    let card = h.action("wl-week-next");
    assert!(button_by_id(&card, "wl-week-next").is_none());
    assert!(button_by_id(&card, "wl-submit").is_none());
}

#[test]
fn logging_marks_the_timesheet_stale_so_back_reloads_it() {
    let mut h = Harness::new();
    h.file("worklogDate%20%3E%3D%20%22", "week_search.json");
    h.init();
    h.action("hours");
    h.click("DEMO-1#1");
    h.type_in("wl-duration", "1h");
    h.action(&day_id(0));
    h.action("wl-submit");
    let before = h.urls_containing("worklogAuthor").len();
    h.action("back");
    assert_eq!(h.urls_containing("worklogAuthor").len(), before + 1);
    let before = h.urls_containing("worklogAuthor").len();
    h.click("DEMO-1#1");
    h.action("back");
    assert_eq!(
        h.urls_containing("worklogAuthor").len(),
        before,
        "fresh sheet is kept"
    );
}

#[test]
fn transport_error_warns_that_the_worklog_may_exist() {
    let mut h = Harness::new();
    detail(&mut h);
    fill(&mut h, "1h", &[4]);
    h.fail_post("timed out reading https://demo.example.net: Authorization: Basic c2VjcmV0");
    let card = h.action("wl-submit");
    let text = notice(&card).unwrap();
    assert_eq!(
        text,
        "1 falharam: o apontamento pode ter sido gravado; confira no Jira antes de repetir"
    );
    assert!(!text.contains("Basic") && !text.contains("timed out"));
    let day = button_by_id(&card, &day_id(4)).unwrap();
    assert!(day.active, "the day stays selected");
    assert_eq!(h.fake.posts.borrow().len(), 1, "the request was sent once");
}

#[test]
fn base_url_with_a_path_cannot_log_and_says_why() {
    let mut h = Harness::new();
    friday(&mut h);
    h.try_init_at("https://host.example.net/jira", &[]).unwrap();
    h.click("DEMO-1");
    fill(&mut h, "1h", &[4]);
    let text = notice(&h.action("wl-submit")).unwrap();
    assert!(text.contains("sem caminho"), "{text}");
    let text = notice(&h.menu("DEMO-1", "log-30")).unwrap();
    assert!(text.contains("sem caminho"), "{text}");
    assert!(h.fake.posts.borrow().is_empty());

    h.try_init_at("https://host.example.net/", &[]).unwrap();
    h.menu("DEMO-1", "log-30");
    assert_eq!(
        h.fake.posts.borrow().len(),
        1,
        "a trailing slash is not a path"
    );
}
