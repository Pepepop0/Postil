//! The timer and the connection test.

mod common;

use common::{Harness, body_buttons, button_by_id, day_id, input_value, notice, texts};
use jira::timer::round_up;
use postil_sdk::Event;

const TIMER_FILE: &str = "timer.json";

fn stored(h: &Harness) -> Vec<u8> {
    h.storage
        .files
        .borrow()
        .get(TIMER_FILE)
        .cloned()
        .unwrap_or_default()
}

fn advance(h: &Harness, secs: u64) {
    h.clock.set(h.clock.get() + secs);
}

#[test]
fn timer_stop_rounds_up_to_step() {
    for (config, elapsed, expected) in [
        (None, 11 * 60 + 1, "15m"),
        (None, 5 * 60, "5m"),
        (None, 5 * 3600 + 61, "5h05"),
        (Some("15"), 16 * 60, "30m"),
        (Some("30"), 11 * 60, "30m"),
        (Some("1"), 61, "2m"),
        (Some("7"), 60, "5m"),
    ] {
        let mut h = Harness::new();
        match config {
            Some(step) => h.init_with(&[("round_minutes", step)]),
            None => h.init(),
        };
        h.menu("DEMO-1", "timer-start");
        advance(&h, elapsed);
        let card = h.action("timer-stop");
        assert_eq!(
            input_value(&card, "wl-duration").as_deref(),
            Some(expected),
            "{config:?} {elapsed}"
        );
        let today = button_by_id(&card, &day_id(0)).unwrap();
        assert!(today.active, "today is selected");
        assert!(stored(&h).is_empty(), "timer.json emptied");
        assert!(h.fake.posts.borrow().is_empty(), "stopping never logs");
    }
    assert_eq!(round_up(1, 15), 15 * 60);
}

#[test]
fn timer_stop_zero_is_one_step() {
    let mut h = Harness::new();
    h.init_with(&[("round_minutes", "15")]);
    h.menu("DEMO-1", "timer-start");
    let card = h.action("timer-stop");
    assert_eq!(input_value(&card, "wl-duration").as_deref(), Some("15m"));
    assert_eq!(round_up(0, 5), 300);

    // A clock that went backwards counts as zero.
    h.menu("DEMO-1", "timer-start");
    h.clock.set(h.clock.get() - 600);
    let card = h.action("timer-stop");
    assert_eq!(input_value(&card, "wl-duration").as_deref(), Some("15m"));
}

#[test]
fn second_start_is_refused() {
    let mut h = Harness::new();
    h.init();
    let card = h.menu("DEMO-1", "timer-start");
    assert_eq!(
        notice(&card).as_deref(),
        Some("Cronômetro iniciado em DEMO-1")
    );
    let saved = stored(&h);
    advance(&h, 60);
    let card = h.menu("DEMO-22", "timer-start");
    let text = notice(&card).unwrap();
    assert!(
        text.contains("DEMO-1") && !text.contains("DEMO-22"),
        "{text}"
    );
    assert_eq!(stored(&h), saved, "the running timer is untouched");
    assert!(texts(&card)[0].starts_with("DEMO-1 "));
}

#[test]
fn timer_state_survives_restart() {
    let mut h = Harness::new();
    h.init();
    h.menu("DEMO-22", "timer-start");
    let saved: serde_json::Value = serde_json::from_slice(&stored(&h)).unwrap();
    assert_eq!(saved["key"], "DEMO-22");
    assert_eq!(saved["summary"], "Write docs");
    assert_eq!(saved["start"], common::start());

    advance(&h, 3600 + 125);
    h.restart();
    let card = h.init();
    assert_eq!(texts(&card)[0], "DEMO-22 1:02:05");
    assert!(button_by_id(&card, "timer-stop").is_some());
    assert_eq!(card.refresh_secs, Some(1));
}

#[test]
fn corrupt_timer_file_is_ignored() {
    for garbage in [
        &b"{not json"[..],
        b"\xff\xfe",
        br#"{"key":"../x","summary":"","start":1}"#,
    ] {
        let mut h = Harness::new();
        h.storage
            .files
            .borrow_mut()
            .insert(TIMER_FILE.to_owned(), garbage.to_vec());
        let card = h.init();
        assert_eq!(card.refresh_secs, None);
        assert!(button_by_id(&card, "timer-stop").is_none());
        assert!(stored(&h).is_empty(), "the file is deleted");
        let card = h.menu("DEMO-1", "timer-start");
        assert_eq!(card.refresh_secs, Some(1), "a new timer can start");
    }
}

#[test]
fn timer_card_refreshes_every_second_only_while_running() {
    let mut h = Harness::new();
    assert_eq!(h.init().refresh_secs, None);
    assert_eq!(h.menu("DEMO-1", "timer-start").refresh_secs, Some(1));
    advance(&h, 1);
    assert_eq!(h.send(Event::Refresh).refresh_secs, Some(1));
    assert_eq!(h.click("DEMO-1").refresh_secs, Some(1), "detail too");
    assert_eq!(h.action("timer-stop").refresh_secs, None);
    assert_eq!(h.action("back").refresh_secs, None);
}

#[test]
fn timer_ticks_do_not_reload_issues_until_the_normal_interval() {
    let mut h = Harness::new();
    h.init();
    h.menu("DEMO-1", "timer-start");
    let searches = h.urls_containing("/search/jql").len();
    advance(&h, 1);
    let card = h.send(Event::Refresh);
    assert_eq!(texts(&card)[0], "DEMO-1 0:00:01");
    assert_eq!(h.urls_containing("/search/jql").len(), searches);
    advance(&h, 300);
    h.send(Event::Refresh);
    assert_eq!(h.urls_containing("/search/jql").len(), searches + 1);
}

#[test]
fn stop_with_unloadable_detail_keeps_the_timer() {
    let mut h = Harness::new();
    h.init();
    h.menu("DEMO-1", "timer-start");
    h.route("/issue/DEMO-1?", 500, "");
    let card = h.action("timer-stop");
    assert!(texts(&card).iter().any(|t| t.starts_with("Erro:")));
    assert!(!stored(&h).is_empty());
    assert_eq!(card.refresh_secs, Some(1));
}

#[test]
fn timer_disabled_hides_every_control() {
    let mut h = Harness::new();
    let card = h.init_with(&[("timer", "false")]);
    assert!(
        common::items(&card, 0)[0]
            .menu
            .iter()
            .all(|b| b.id != "timer-start")
    );
    let card = h.menu("DEMO-1", "timer-start");
    assert_eq!(card.refresh_secs, None);
    assert!(stored(&h).is_empty());
    let card = h.click("DEMO-1");
    assert!(
        body_buttons(&card)
            .iter()
            .all(|b| !b.id.starts_with("timer-"))
    );
}

#[test]
fn detail_starts_and_stops_the_timer() {
    let mut h = Harness::new();
    h.init();
    h.click("DEMO-1");
    let card = h.action("timer-start");
    assert!(button_by_id(&card, "timer-stop").is_some());
    assert_eq!(
        common::input_value(&card, "wl-duration").as_deref(),
        Some("")
    );
    advance(&h, 61);
    let card = h.action("timer-stop");
    assert_eq!(input_value(&card, "wl-duration").as_deref(), Some("5m"));
}

#[test]
fn test_connection_reads_myself() {
    let mut h = Harness::new();
    h.init();
    let card = h.action("test-connection");
    assert!(h.last_url().ends_with("/rest/api/2/myself"));
    assert_eq!(notice(&card).as_deref(), Some("Conectado como Demo Me"));
    assert!(h.fake.posts.borrow().is_empty());

    h.route("/myself", 401, "{}");
    let card = h.action("test-connection");
    assert_eq!(
        notice(&card).as_deref(),
        Some("Falha na conexão: 401: token rejected")
    );

    let mut h = Harness::new();
    h.try_init_at("https://acme.atlassian.net", &[]).unwrap();
    h.action("test-connection");
    assert!(h.last_url().ends_with("/rest/api/3/myself"));
}
