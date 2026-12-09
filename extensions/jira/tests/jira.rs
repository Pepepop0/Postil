use jira::mapping::{DEFAULT_JQL, card, search_url};
use postil_sdk::{Component, percent_encode};

const FIXTURE: &[u8] = include_bytes!("fixtures/search.json");

#[test]
fn maps_search_response_to_list() {
    let card = card("https://demo.example.net/", 200, FIXTURE).unwrap();
    assert_eq!(card.title, "Jira");
    let Component::Metric(metric) = &card.body[0] else {
        panic!("expected metric");
    };
    assert_eq!(
        (metric.label.as_str(), metric.value.as_str()),
        ("Abertas", "2")
    );
    let Component::Items(spec) = &card.body[1] else {
        panic!("expected items");
    };
    let items = &spec.items;
    assert!(!spec.reorderable);
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].id, "DEMO-1");
    assert_eq!(items[0].title, "Fix the login page");
    assert_eq!(items[0].subtitle.as_deref(), Some("DEMO-1"));
    assert_eq!(items[0].badge.as_deref(), Some("In Progress"));
    assert_eq!(
        items[0].url.as_deref(),
        Some("https://demo.example.net/browse/DEMO-1")
    );
    assert_eq!(card.buttons[0].id, "refresh");
}

#[test]
fn maps_401_to_error_text() {
    let error = card("https://demo.example.net", 401, b"{}").unwrap_err();
    assert_eq!(error, "401: token rejected");
}

#[test]
fn invalid_json_is_an_error() {
    assert!(card("https://demo.example.net", 200, b"<html>").is_err());
}

#[test]
fn encodes_jql_in_search_url() {
    assert_eq!(percent_encode("a b=\"c\"&d"), "a%20b%3D%22c%22%26d");
    let url = search_url("https://demo.example.net/", DEFAULT_JQL);
    assert!(url.starts_with("https://demo.example.net/rest/api/3/search/jql?jql=assignee%20%3D%20currentUser%28%29%20AND"));
    assert!(url.ends_with("&fields=summary,status&maxResults=20"));
    assert!(!url.contains(' '));
}
