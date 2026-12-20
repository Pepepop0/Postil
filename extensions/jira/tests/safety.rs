//! The extension writes to Jira only through `POST .../worklog`; every other request is one of
//! a fixed set of GETs.

mod common;

use common::{BASE, Harness};
use jira::endpoints::{Api, Method, Request, Search, SprintIssues, SprintState};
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
        ["rest", "api", "2" | "3", "myself"] | ["rest", "api", "3", "search", "jql"] => true,
        ["rest", "api", "3", "issue", key] => is_key(key),
        ["rest", "api", "3", "issue", key, "worklog" | "comment"] => is_key(key),
        ["rest", "agile", "1.0", "board", id, "sprint"] => {
            is_number(id) && matches!(query, "state=active" | "state=future")
        }
        ["rest", "agile", "1.0", "sprint", id, "issue"] => is_number(id),
        _ => false,
    }
}

/// One sample per `Request` variant. The exhaustive `match` in `variant_index` stops compiling
/// when a variant is added, and `every_variant_has_a_sample` then fails until a sample exists.
fn samples<'a>(key: &'a IssueKey) -> Vec<Request<'a>> {
    vec![
        Request::Myself,
        Request::Whoami(Api::V2),
        Request::Whoami(Api::V3),
        Request::WorklogPost { key, api: Api::V2 },
        Request::WorklogPost { key, api: Api::V3 },
        Request::Search(Search {
            jql: "a b",
            fields: "summary",
            max_results: 5,
            page_token: Some("t"),
        }),
        Request::Issue(key),
        Request::Comments(key),
        Request::Worklog {
            key,
            max_results: 50,
        },
        Request::BoardSprints {
            board: 7,
            state: SprintState::Active,
        },
        Request::BoardSprints {
            board: 7,
            state: SprintState::Future,
        },
        Request::SprintIssues {
            sprint: 42,
            query: SprintIssues {
                jql: "x",
                max_results: 5,
                start_at: Some(5),
            },
        },
    ]
}

const VARIANTS: usize = 9;

fn variant_index(request: &Request) -> usize {
    match request {
        Request::Myself => 0,
        Request::Search(_) => 1,
        Request::Issue(_) => 2,
        Request::Comments(_) => 3,
        Request::Worklog { .. } => 4,
        Request::BoardSprints { .. } => 5,
        Request::SprintIssues { .. } => 6,
        Request::Whoami(_) => 7,
        Request::WorklogPost { .. } => 8,
    }
}

#[test]
fn every_variant_has_a_sample() {
    let key = IssueKey::parse("demo-1").unwrap();
    let mut seen = [false; VARIANTS];
    for request in samples(&key) {
        seen[variant_index(&request)] = true;
    }
    assert!(
        seen.iter().all(|covered| *covered),
        "add a sample for the new Request variant"
    );
}

#[test]
fn only_read_endpoints_are_ever_requested() {
    let key = IssueKey::parse("demo-1").unwrap();
    let reads = samples(&key)
        .into_iter()
        .filter(|request| request.method() == Method::Get);
    for request in reads {
        let url = request.url(BASE);
        assert!(is_allowed(&url), "{url}");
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
fn manifest_declares_only_http_and_storage() {
    let manifest: toml::Table = include_str!("../manifest.toml").parse().unwrap();
    let capabilities = manifest["capabilities"].as_array().unwrap();
    let names: Vec<_> = capabilities.iter().filter_map(|c| c.as_str()).collect();
    assert_eq!(names, ["http", "storage"]);
    assert_eq!(manifest["sdk"].as_integer(), Some(4));
    assert!(manifest.get("files").is_none(), "no [files] table");

    let rules = manifest["http"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "exactly one [[http]] rule");
    let rule = rules[0].as_table().unwrap();
    assert_eq!(
        rule.get("host_config").and_then(|v| v.as_str()),
        Some("base_url")
    );
    assert_eq!(rule.get("auth").and_then(|v| v.as_str()), Some("basic"));
    assert_eq!(rule.get("secret").and_then(|v| v.as_str()), Some("token"));
    assert_eq!(
        rule.get("user_config").and_then(|v| v.as_str()),
        Some("email")
    );
    assert!(rule.get("host").is_none());
    let write_paths = rule["write_paths"].as_array().unwrap();
    let write_paths: Vec<_> = write_paths.iter().filter_map(|p| p.as_str()).collect();
    assert_eq!(write_paths, ["/rest/api/*/issue/*/worklog"]);
}

/// `/rest/api/{2|3}/issue/<KEY>/worklog`, the shape the manifest's `write_paths` allows.
fn is_worklog_post(url: &str) -> bool {
    let path = url
        .strip_prefix("https://")
        .and_then(|rest| rest.find('/').map(|at| &rest[at..]));
    let Some(path) = path else {
        return false;
    };
    let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    matches!(
        parts.as_slice(),
        ["rest", "api", "2" | "3", "issue", key, "worklog"] if is_key(key)
    )
}

#[test]
fn only_worklog_post_exists() {
    let key = IssueKey::parse("demo-1").unwrap();
    let writes: Vec<Request> = samples(&key)
        .into_iter()
        .filter(|request| request.method() == Method::Post)
        .collect();
    assert!(!writes.is_empty());
    for request in &writes {
        assert!(matches!(request, Request::WorklogPost { .. }));
        assert!(is_worklog_post(&request.url(BASE)), "{}", request.url(BASE));
    }

    // Every user path that can write, on both API generations.
    let mut h = Harness::new();
    h.init();
    h.click("DEMO-1");
    h.type_in("wl-duration", "1h");
    h.action(&format!("wl-day-{}", common::start() / 86_400));
    h.action("wl-submit");
    h.menu("DEMO-1", "log-30");
    h.menu("DEMO-1", "log-120");
    h.menu("DEMO-1", "timer-start");
    h.action("timer-stop");
    h.type_in("wl-duration", "30m");
    h.action("wl-submit");
    h.action("test-connection");
    h.try_init_at("https://acme.atlassian.net", &[]).unwrap();
    h.menu("DEMO-1", "log-60");
    let posts = h.fake.posts.borrow();
    assert!(posts.len() >= 4, "only {} posts", posts.len());
    for post in posts.iter() {
        assert!(is_worklog_post(&post.url), "forbidden POST: {}", post.url);
    }
}
