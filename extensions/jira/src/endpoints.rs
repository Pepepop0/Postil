//! Every request this extension can send. `Request` is the single source of truth: one variant
//! per endpoint, an exhaustive `url` and an exhaustive `allowed` that is true only for reads.
//! `Client` refuses anything not allowed, and `tests/safety.rs` pins the set.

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

/// Every variant is a GET on a read-only Jira Cloud resource.
pub enum Request<'a> {
    Myself,
    Search(Search<'a>),
    Issue(&'a IssueKey),
    Comments(&'a IssueKey),
    Worklog {
        key: &'a IssueKey,
        max_results: u32,
    },
    BoardSprints {
        board: u64,
        state: SprintState,
    },
    SprintIssues {
        sprint: u64,
        query: SprintIssues<'a>,
    },
}

impl Request<'_> {
    /// Path and query, without the base url.
    fn path_and_query(&self) -> String {
        match self {
            Request::Myself => "/rest/api/3/myself".to_owned(),
            Request::Search(search) => search_path(search),
            Request::Issue(key) => format!("/rest/api/3/issue/{key}?fields={DETAIL_FIELDS}"),
            Request::Comments(key) => {
                format!("/rest/api/3/issue/{key}/comment?maxResults=10&orderBy=-created")
            }
            Request::Worklog { key, max_results } => {
                format!("/rest/api/3/issue/{key}/worklog?maxResults={max_results}")
            }
            Request::BoardSprints { board, state } => {
                let state = match state {
                    SprintState::Active => "active",
                    SprintState::Future => "future",
                };
                format!("/rest/agile/1.0/board/{board}/sprint?state={state}")
            }
            Request::SprintIssues { sprint, query } => sprint_issues_path(*sprint, query),
        }
    }

    pub fn url(&self, base: &str) -> String {
        format!("{}{}", base.trim_end_matches('/'), self.path_and_query())
    }

    /// True only for variants that read. A future variant that writes must return false here.
    pub fn allowed(&self) -> bool {
        match self {
            Request::Myself
            | Request::Search(_)
            | Request::Issue(_)
            | Request::Comments(_)
            | Request::Worklog { .. }
            | Request::BoardSprints { .. }
            | Request::SprintIssues { .. } => true,
        }
    }
}

fn search_path(search: &Search) -> String {
    let jql = percent_encode(search.jql);
    let fields = search.fields;
    let max = search.max_results;
    let mut path = format!("/rest/api/3/search/jql?jql={jql}&fields={fields}&maxResults={max}");
    if let Some(token) = search.page_token {
        path.push_str("&nextPageToken=");
        path.push_str(&percent_encode(token));
    }
    path
}

fn sprint_issues_path(sprint: u64, query: &SprintIssues) -> String {
    let jql = percent_encode(query.jql);
    let max = query.max_results;
    let mut path = format!(
        "/rest/agile/1.0/sprint/{sprint}/issue?jql={jql}&fields={ISSUE_FIELDS}&maxResults={max}"
    );
    if let Some(start) = query.start_at {
        path.push_str(&format!("&startAt={start}"));
    }
    path
}

/// A browser link shown to the user; the extension never requests it.
pub fn browse(base: &str, key: &IssueKey) -> String {
    format!("{}/browse/{key}", base.trim_end_matches('/'))
}
