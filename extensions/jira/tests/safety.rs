//! The extension must never write to Jira: every request is one of a fixed set of GETs.

mod common;

use common::{BASE, Harness};
use jira::endpoints::{self, Search, SprintIssues, SprintState};
use jira::key::IssueKey;
use postil_sdk::Event;

fn is_key(text: &str) -> bool {
    IssueKey::parse(text).is_some_and(|key| key.as_str() == text)
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// `/rest/api/3/myself`, `search/jql`, `issue/<KEY>[/worklog|/comment]`, and the two agile reads.
fn is_allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix(BASE) else {
        return false;
    };
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    match parts.as_slice() {
        ["rest", "api", "3", "myself"] | ["rest", "api", "3", "search", "jql"] => true,
        ["rest", "api", "3", "issue", key] => is_key(key),
        ["rest", "api", "3", "issue", key, "worklog" | "comment"] => is_key(key),
        ["rest", "agile", "1.0", "board", id, "sprint"] => {
            is_number(id) && matches!(query, "state=active" | "state=future")
        }
        ["rest", "agile", "1.0", "sprint", id, "issue"] => is_number(id),
        _ => false,
    }
}

#[test]
fn only_read_endpoints_are_ever_requested() {
    let key = IssueKey::parse("demo-1").unwrap();
    let search = Search {
        jql: "a b",
        fields: "summary",
        max_results: 5,
        page_token: Some("t"),
    };
    let sprint = SprintIssues {
        jql: "x",
        max_results: 5,
        start_at: Some(5),
    };
    let direct = [
        endpoints::myself(BASE),
        endpoints::search(BASE, &search),
        endpoints::issue(BASE, &key),
        endpoints::comments(BASE, &key),
        endpoints::worklog(BASE, &key, 50),
        endpoints::board_sprints(BASE, 7, SprintState::Active),
        endpoints::board_sprints(BASE, 7, SprintState::Future),
        endpoints::sprint_issues(BASE, 42, &sprint),
    ];
    for url in &direct {
        assert!(is_allowed(url), "{url}");
    }
    assert!(!is_allowed(
        "https://demo.example.net/rest/api/3/issue/DEMO-1/transitions"
    ));
    assert!(!is_allowed("https://demo.example.net/rest/api/3/issue"));

    let mut h = Harness::new();
    h.file("worklogDate%20%3E%3D%20%22", "week_search.json");
    h.file("/board/7/sprint?state=active", "board_sprints_active.json");
    h.file("/sprint/42/issue", "sprint_issues.json");
    h.file("/search/jql", "search_page1.json");
    h.init_with(&[("board", "7")]);
    h.submit("text \" with \\ odd");
    h.action("load-more");
    for id in [
        "filter-sprint",
        "filter-logged",
        "filter-viewed",
        "filter-done",
    ] {
        h.action(id);
    }
    h.click("DEMO-1");
    h.action("refresh");
    h.action("back");
    h.action("hours");
    h.action("week-previous");
    h.click("DEMO-22#4");
    h.send(Event::Refresh);

    let requests = h.fake.requests.borrow();
    assert!(requests.len() > 20, "only {} requests", requests.len());
    for url in requests.iter() {
        assert!(is_allowed(url), "forbidden request: {url}");
    }
    assert!(
        requests
            .iter()
            .any(|url| url.contains("/rest/agile/1.0/sprint/42/issue"))
    );
}

#[test]
fn manifest_declares_only_the_http_capability() {
    let manifest: toml::Table = include_str!("../manifest.toml").parse().unwrap();
    let capabilities = manifest["capabilities"].as_array().unwrap();
    assert_eq!(capabilities.len(), 1);
    assert_eq!(capabilities[0].as_str(), Some("http"));
    assert_eq!(manifest["sdk"].as_integer(), Some(2));
}
