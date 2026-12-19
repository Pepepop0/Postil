//! Every request this extension can send. `Request` is the single source of truth: one variant
//! per endpoint, an exhaustive `url` and an exhaustive `method`. The only write is
//! `WorklogPost`; `Client` sends each request with its own method only, and `tests/safety.rs`
//! pins the set.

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

/// The REST API generation: Jira Cloud serves v3 (ADF documents), other installs v2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    V2,
    V3,
}

impl Api {
    pub fn for_base(base: &str) -> Self {
        let host = base.split("://").last().unwrap_or(base);
        let host = host.split(['/', ':']).next().unwrap_or(host);
        if host.to_ascii_lowercase().ends_with(".atlassian.net") {
            Api::V3
        } else {
            Api::V2
        }
    }

    fn number(self) -> u8 {
        match self {
            Api::V2 => 2,
            Api::V3 => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
}

/// Every variant is a GET on a read-only Jira resource, except `WorklogPost`.
pub enum Request<'a> {
    Myself,
    /// The connection test: who the credentials belong to, on the install's API version.
    Whoami(Api),
    /// The single write: logs work on an issue.
    WorklogPost {
        key: &'a IssueKey,
        api: Api,
    },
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
            Request::Whoami(api) => format!("/rest/api/{}/myself", api.number()),
            Request::WorklogPost { key, api } => {
                format!("/rest/api/{}/issue/{key}/worklog", api.number())
            }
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

    /// `Post` only for the worklog write; a future variant that writes must say so here.
    pub fn method(&self) -> Method {
        match self {
            Request::WorklogPost { .. } => Method::Post,
            Request::Myself
            | Request::Whoami(_)
            | Request::Search(_)
            | Request::Issue(_)
            | Request::Comments(_)
            | Request::Worklog { .. }
            | Request::BoardSprints { .. }
            | Request::SprintIssues { .. } => Method::Get,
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
