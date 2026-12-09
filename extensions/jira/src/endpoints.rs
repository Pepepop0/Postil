//! Every request URL this extension can send, as named functions. All of them are GETs on
//! read-only Jira Cloud REST v3 resources; `tests/safety.rs` pins the allowed set.

use postil_sdk::percent_encode;

use crate::key::IssueKey;

pub const ISSUE_FIELDS: &str = "summary,status,issuetype,priority,updated,assignee,timespent,timeoriginalestimate,timeestimate,project,parent";
const DETAIL_FIELDS: &str = "summary,status,issuetype,priority,assignee,reporter,labels,description,updated,created,timetracking,timespent,timeoriginalestimate,timeestimate,project,parent";

pub struct Search<'a> {
    pub jql: &'a str,
    pub fields: &'a str,
    pub max_results: u32,
    pub page_token: Option<&'a str>,
}

fn api(base: &str, path: &str) -> String {
    format!("{}/rest/api/3/{path}", base.trim_end_matches('/'))
}

pub fn myself(base: &str) -> String {
    api(base, "myself")
}

pub fn search(base: &str, request: &Search) -> String {
    let jql = percent_encode(request.jql);
    let fields = request.fields;
    let max = request.max_results;
    let mut url = api(
        base,
        &format!("search/jql?jql={jql}&fields={fields}&maxResults={max}"),
    );
    if let Some(token) = request.page_token {
        url.push_str("&nextPageToken=");
        url.push_str(&percent_encode(token));
    }
    url
}

#[derive(Debug, Clone, Copy)]
pub enum SprintState {
    Active,
    Future,
}

pub struct SprintIssues<'a> {
    pub jql: &'a str,
    pub max_results: u32,
    pub start_at: Option<u32>,
}

pub fn board_sprints(base: &str, board: u64, state: SprintState) -> String {
    let state = match state {
        SprintState::Active => "active",
        SprintState::Future => "future",
    };
    format!(
        "{}/rest/agile/1.0/board/{board}/sprint?state={state}",
        base.trim_end_matches('/')
    )
}

pub fn sprint_issues(base: &str, sprint: u64, request: &SprintIssues) -> String {
    let jql = percent_encode(request.jql);
    let max = request.max_results;
    let mut url = format!(
        "{}/rest/agile/1.0/sprint/{sprint}/issue?jql={jql}&fields={ISSUE_FIELDS}&maxResults={max}",
        base.trim_end_matches('/')
    );
    if let Some(start) = request.start_at {
        url.push_str(&format!("&startAt={start}"));
    }
    url
}

pub fn issue(base: &str, key: &IssueKey) -> String {
    api(base, &format!("issue/{key}?fields={DETAIL_FIELDS}"))
}

pub fn comments(base: &str, key: &IssueKey) -> String {
    api(
        base,
        &format!("issue/{key}/comment?maxResults=10&orderBy=-created"),
    )
}

pub fn worklog(base: &str, key: &IssueKey, max_results: u32) -> String {
    api(
        base,
        &format!("issue/{key}/worklog?maxResults={max_results}"),
    )
}

/// A browser link shown to the user; the extension never requests it.
pub fn browse(base: &str, key: &IssueKey) -> String {
    format!("{}/browse/{key}", base.trim_end_matches('/'))
}
