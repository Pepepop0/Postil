use gitlab::mapping::*;
use postil_sdk::Component;

const ASSIGNED: &[u8] = include_bytes!("fixtures/merge_requests.json");
const REVIEW: &[u8] = include_bytes!("fixtures/review_merge_requests.json");
const ISSUES: &[u8] = include_bytes!("fixtures/issues.json");
const USER: &[u8] = include_bytes!("fixtures/user.json");

#[test]
fn maps_merge_requests_and_issues() {
    assert_eq!(parse_username(USER).unwrap(), "demo-user");
    let merge_requests = merge_unique(
        parse_merge_requests(ASSIGNED, None).unwrap(),
        parse_merge_requests(REVIEW, Some("Review")).unwrap(),
    );
    let card = card(merge_requests, parse_issues(ISSUES).unwrap());
    assert_eq!(card.title, "GitLab");
    assert!(matches!(&card.body[0], Component::Text(t) if t == "Merge requests"));
    assert!(matches!(&card.body[2], Component::Text(t) if t == "Issues"));
    let Component::Items(spec) = &card.body[1] else {
        panic!("expected items");
    };
    let mrs = &spec.items;
    assert_eq!(mrs.len(), 3);
    assert_eq!(mrs[0].subtitle.as_deref(), Some("acme/app!7"));
    assert_eq!(mrs[0].badge, None);
    assert_eq!(mrs[0].id, mrs[0].url.clone().unwrap());
    assert_eq!(mrs[1].badge.as_deref(), Some("Draft"));
    assert_eq!(mrs[2].badge.as_deref(), Some("Review"));
    let Component::Items(spec) = &card.body[3] else {
        panic!("expected items");
    };
    let issues = &spec.items;
    assert_eq!(issues[0].subtitle.as_deref(), Some("acme/app#12"));
    assert_eq!(
        issues[0].url.as_deref(),
        Some("https://gitlab.example.com/acme/app/-/issues/12")
    );
    assert_eq!(card.buttons[0].id, "refresh");
}

#[test]
fn maps_401_to_error_text() {
    assert_eq!(check_status(401).unwrap_err(), "401: token rejected");
    assert!(check_status(200).is_ok());
    assert!(parse_issues(b"nope").is_err());
}

#[test]
fn builds_documented_query_urls() {
    let base = "https://gitlab.example.com/";
    assert_eq!(
        assigned_merge_requests_url(base),
        "https://gitlab.example.com/api/v4/merge_requests?scope=assigned_to_me&state=opened&per_page=20"
    );
    assert_eq!(
        review_merge_requests_url(base, "demo-user"),
        "https://gitlab.example.com/api/v4/merge_requests?scope=all&state=opened&reviewer_username=demo-user&per_page=20"
    );
    assert_eq!(user_url(base), "https://gitlab.example.com/api/v4/user");
}

#[test]
fn encodes_reviewer_username_in_query() {
    let url = review_merge_requests_url("https://gitlab.example.com", "a b&c=d");
    assert!(url.contains("reviewer_username=a%20b%26c%3Dd&per_page=20"));
}

#[test]
fn failed_request_error_names_the_request() {
    assert_eq!(
        label_error("merge requests", "401: token rejected".to_owned()),
        "merge requests: 401: token rejected"
    );
}
