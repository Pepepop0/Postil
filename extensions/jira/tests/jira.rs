mod common;

use common::{Harness, active, card_button_ids, chips, ids, items, labels, last_text, metric};
use postil_sdk::{Component, Event, InputStyle};

#[test]
fn maps_search_response_to_list() {
    let mut h = Harness::new();
    let card = h.init();
    assert_eq!(card.title, "Jira");

    let Component::Input(search) = &card.body[0] else {
        panic!("search input first");
    };
    assert_eq!(search.id, "search");
    assert_eq!(search.style, InputStyle::Search);
    assert!(search.autofocus);

    let rows = items(&card, 0);
    assert_eq!(ids(&card), ["DEMO-1", "DEMO-22", "DEMO-3"]);
    assert_eq!(rows[0].title, "Fix the login page");
    assert_eq!(rows[0].subtitle.as_deref(), Some("DEMO-1 · Task · High"));
    assert_eq!(rows[0].meta.as_deref(), Some("há 5 min"));
    assert_eq!(rows[0].badge.as_deref(), Some("In Progress"));
    assert_eq!(rows[0].color.as_deref(), Some("azul"));
    assert_eq!(rows[0].url, None);
    assert_eq!(rows[1].meta.as_deref(), Some("ontem"));
    assert_eq!(rows[1].color.as_deref(), Some("cinza"));
    assert_eq!(rows[2].subtitle.as_deref(), Some("DEMO-3 · Story"));
    assert_eq!(rows[2].meta.as_deref(), Some("20 out"));
    assert_eq!(rows[2].color.as_deref(), Some("verde"));

    let counter = metric(&card);
    assert_eq!(
        (counter.label.as_str(), counter.value.as_str()),
        ("Abertas", "3")
    );
    assert_eq!(card_button_ids(&card), ["refresh"]);
    assert_eq!(active(&chips(&card)), ["Minhas abertas"]);
}

#[test]
fn maps_401_to_error_text() {
    let mut h = Harness::new();
    h.route("/search/jql", 401, "{}");
    let error = h.try_init(&[]).unwrap_err();
    assert_eq!(error, "search: 401: token rejected");
}

#[test]
fn invalid_json_is_an_error() {
    let mut h = Harness::new();
    h.route("/search/jql", 200, "<html>");
    let error = h.try_init(&[]).unwrap_err();
    assert!(error.starts_with("search: invalid response"), "{error}");
}

#[test]
fn host_errors_and_missing_config_pass_through() {
    let mut h = Harness::new();
    let error = h.app.update(Event::Init(Vec::new())).unwrap_err();
    assert_eq!(error, "missing config key base_url");

    let mut h = Harness::new();
    let error = h.try_init(&[("board", "not a board")]).unwrap_err();
    assert!(error.starts_with("config key board must be"), "{error}");
}

#[test]
fn encodes_jql_in_search_url() {
    let mut h = Harness::new();
    h.init();
    let url = h.last_url();
    let expected = "https://demo.example.net/rest/api/3/search/jql?jql=assignee%20%3D%20currentUser%28%29%20AND%20statusCategory%20%21%3D%20Done%20ORDER%20BY%20updated%20DESC&fields=summary,status,issuetype,priority,updated,assignee,timespent,timeoriginalestimate,timeestimate,project,parent&maxResults=30";
    assert_eq!(url, expected);
    assert!(!url.contains(' '));
}

#[test]
fn config_jql_replaces_the_default_open_filter() {
    let mut h = Harness::new();
    h.init_with(&[("jql", "project = DEMO ORDER BY created ASC")]);
    assert!(
        h.last_url()
            .contains("jql=project%20%3D%20DEMO%20ORDER%20BY%20created%20ASC&")
    );
    h.submit("login");
    let url = h.last_url();
    assert!(url.contains("jql=%28project%20%3D%20DEMO%29%20AND%20text%20~%20%22login%22%20ORDER%20BY%20created%20ASC&"));
}

#[test]
fn load_more_accumulates_pages_with_the_token() {
    let mut h = Harness::new();
    h.file("/search/jql", "search_page1.json");
    let card = h.init();
    assert_eq!(metric(&card).value, "2+");
    assert_eq!(card_button_ids(&card), ["refresh", "load-more"]);

    h.file("/search/jql", "search_page2.json");
    let card = h.action("load-more");
    assert!(h.last_url().ends_with("&nextPageToken=tok%2F1%2B2"));
    assert_eq!(ids(&card), ["DEMO-1", "DEMO-22", "DEMO-3"]);
    assert_eq!(metric(&card).value, "3");
    assert_eq!(card_button_ids(&card), ["refresh"]);
}

#[test]
fn load_more_stops_at_one_hundred_items() {
    let mut h = Harness::new();
    let issues: Vec<_> = (1..=20)
        .map(|n| serde_json::json!({"key": format!("DEMO-{n}"), "fields": {"summary": "x"}}))
        .collect();
    let page = serde_json::json!({"issues": issues, "nextPageToken": "more", "isLast": false});
    h.route("/search/jql", 200, &page.to_string());
    let mut card = h.init_with(&[("max_results", "20")]);
    for _ in 0..5 {
        card = h.action("load-more");
    }
    assert_eq!(items(&card, 0).len(), 100);
    assert_eq!(metric(&card).value, "100+");
    assert_eq!(card_button_ids(&card), ["refresh"]);
}

#[test]
fn failed_refresh_keeps_the_list_and_appends_an_error_line() {
    let mut h = Harness::new();
    let good = h.init();
    h.route("/search/jql", 429, "{}");
    let card = h.send(Event::Refresh);
    assert_eq!(ids(&card), ids(&good));
    assert_eq!(card.body.len(), good.body.len() + 1);
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Erro: search: 429: rate limited, try again later")
    );

    h.file("/search/jql", "search.json");
    let card = h.send(Event::Refresh);
    assert_eq!(card.body.len(), good.body.len());
}

#[test]
fn failed_filter_switch_keeps_the_previous_chip_active() {
    let mut h = Harness::new();
    h.init();
    h.route("/search/jql", 403, "{}");
    let card = h.action("filter-done");
    assert_eq!(active(&chips(&card)), ["Minhas abertas"]);
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Erro: search: 403: access forbidden")
    );
}

#[test]
fn ignores_events_it_does_not_handle() {
    let mut h = Harness::new();
    h.init();
    let before = h.request_count();
    h.send(Event::TextChanged("x".into()));
    h.send(Event::Submitted(Vec::new()));
    h.send(Event::ItemMenu(common::field("DEMO-1", "x")));
    h.action("unknown");
    assert_eq!(h.request_count(), before);
    assert_eq!(labels(&chips(&h.send(Event::Refresh))).len(), 10);
}
