mod common;

use common::{Harness, active, card_button_ids, chips, headings, ids, metric};

#[test]
fn board_sprint_uses_agile_endpoints_and_falls_back_to_jql() {
    let mut h = Harness::new();
    h.file("/board/7/sprint?state=active", "board_sprints_active.json");
    h.file("/sprint/42/issue", "sprint_issues.json");
    h.init_with(&[(
        "board",
        "https://demo.example.net/jira/software/c/projects/DEMO/boards/7",
    )]);
    let card = h.action("filter-sprint");

    let urls = h.fake.requests.borrow().clone();
    let n = urls.len();
    assert_eq!(
        urls[n - 2],
        "https://demo.example.net/rest/agile/1.0/board/7/sprint?state=active"
    );
    let expected = "https://demo.example.net/rest/agile/1.0/sprint/42/issue?jql=assignee%20%3D%20currentUser%28%29%20ORDER%20BY%20updated%20DESC&fields=summary,status,issuetype,priority,updated,assignee,timespent,timeoriginalestimate,timeestimate,project,parent&maxResults=30";
    assert_eq!(urls[n - 1], expected);
    assert_eq!(headings(&card), ["Sprint 12"]);
    assert_eq!(active(&chips(&card)), ["Minha sprint"]);
    assert_eq!(ids(&card), ["DEMO-1", "DEMO-22"]);
    assert_eq!(metric(&card).value, "2+");
    assert_eq!(card_button_ids(&card), ["refresh", "load-more"]);

    h.file("/sprint/42/issue", "sprint_issues_rest.json");
    let card = h.action("load-more");
    assert!(h.last_url().ends_with("&startAt=2"));
    assert_eq!(h.urls_containing("/board/7/sprint").len(), 1);
    assert_eq!(ids(&card), ["DEMO-1", "DEMO-22", "DEMO-3"]);
    assert_eq!(metric(&card).value, "3");

    // no active sprint: the first future one
    h.file("/board/7/sprint?state=active", "board_sprints_empty.json");
    h.file("/board/7/sprint?state=future", "board_sprints_future.json");
    h.file("/sprint/44/issue", "sprint_issues.json");
    let card = h.action("filter-sprint");
    assert_eq!(headings(&card), ["Sprint 14"]);

    // neither: the openSprints() JQL, no heading
    h.file("/board/7/sprint?state=future", "board_sprints_empty.json");
    let card = h.action("filter-sprint");
    assert!(h.last_url().contains("/rest/api/3/search/jql?jql=assignee%20%3D%20currentUser%28%29%20AND%20sprint%20in%20openSprints%28%29"));
    assert!(headings(&card).is_empty());
}

#[test]
fn without_a_board_the_sprint_chip_uses_open_sprints_jql() {
    let mut h = Harness::new();
    h.init();
    h.action("filter-sprint");
    assert!(h.last_url().contains("sprint%20in%20openSprints%28%29"));
    assert!(h.urls_containing("/rest/agile/").is_empty());
}

#[test]
fn board_setting_accepts_ids_and_urls() {
    for value in [
        "12",
        "https://x.example.net/secure/RapidBoard.jspa?rapidView=12&view=planning",
    ] {
        let mut h = Harness::new();
        h.file("/board/12/sprint?state=active", "board_sprints_active.json");
        h.file("/sprint/42/issue", "sprint_issues.json");
        h.init_with(&[("board", value)]);
        h.action("filter-sprint");
        assert!(h.last_url().contains("/sprint/42/issue"), "{value}");
    }
}
