//! The current user's worklogs for one week: fetched issue by issue, read-only. Anything that
//! cannot be fetched or is cut off is reported as a note, never silently dropped.

use crate::client::Client;
use crate::endpoints::{Request, Search};
use crate::jql;
use crate::key::IssueKey;
use crate::model::{Issue, SearchPage, Worklogs};
use crate::state::HourEntry;
use crate::time::{Local, parse_timestamp, ymd};

const WEEK_ISSUES: usize = 50;
const WORKLOG_LIMIT: u32 = 1000;

pub struct WeekRequest<'a> {
    pub base: &'a str,
    pub me: &'a str,
    pub local: Local,
    /// Local day number of the Monday.
    pub monday: i64,
}

/// The week's entries plus the lines saying why they may be incomplete.
pub struct WeekData {
    pub entries: Vec<HourEntry>,
    pub notes: Vec<String>,
}

struct Issues {
    list: Vec<Issue>,
    more: bool,
}

#[derive(Default)]
struct Gaps {
    failures: Vec<String>,
    truncated: Vec<String>,
}

pub fn fetch(client: &Client, request: &WeekRequest) -> Result<WeekData, String> {
    let issues = collect_issues(client, request)?;
    let total = issues.list.len();
    let mut entries = Vec::new();
    let mut gaps = Gaps::default();
    for issue in &issues.list {
        let Some(key) = IssueKey::parse(&issue.key) else {
            gaps.failures
                .push(format!("search: invalid issue key {}", issue.key));
            continue;
        };
        match issue_entries(client, request, &key, issue) {
            Ok(found) => {
                if found.truncated {
                    gaps.truncated.push(key.to_string());
                }
                entries.extend(found.entries);
            }
            Err(error) => gaps.failures.push(error),
        }
    }
    Ok(WeekData {
        entries,
        notes: notes(&gaps, total, issues.more),
    })
}

fn notes(gaps: &Gaps, total: usize, more: bool) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(first) = gaps.failures.first() {
        let failed = gaps.failures.len();
        notes.push(format!(
            "Parcial: {first} ({failed} de {total} issues falharam)"
        ));
    }
    if more {
        notes.push(format!(
            "Resultado parcial: mais de {WEEK_ISSUES} issues na semana; só as primeiras foram lidas"
        ));
    }
    if !gaps.truncated.is_empty() {
        let keys = gaps.truncated.join(", ");
        notes.push(format!(
            "Resultado parcial: apontamentos truncados em {keys}"
        ));
    }
    notes
}

/// Pages the search with `nextPageToken` up to the issue cap.
fn collect_issues(client: &Client, request: &WeekRequest) -> Result<Issues, String> {
    let query = jql::week_worklogs(&ymd(request.monday), &ymd(request.monday.saturating_add(6)));
    let mut list: Vec<Issue> = Vec::new();
    let mut token: Option<String> = None;
    loop {
        let remaining = WEEK_ISSUES - list.len();
        let search = Search {
            jql: &query,
            fields: "summary",
            max_results: u32::try_from(remaining).unwrap_or(u32::MAX),
            page_token: token.as_deref(),
        };
        let page: SearchPage = client.json("search", request.base, &Request::Search(search))?;
        let more = page.is_last != Some(true) && page.next_page_token.is_some();
        let empty = page.issues.is_empty();
        list.extend(page.issues);
        let overflow = list.len() > WEEK_ISSUES;
        list.truncate(WEEK_ISSUES);
        if overflow || (more && list.len() >= WEEK_ISSUES) || (more && empty) {
            return Ok(Issues { list, more: true });
        }
        if !more {
            return Ok(Issues { list, more: false });
        }
        token = page.next_page_token;
    }
}

struct IssueHours {
    entries: Vec<HourEntry>,
    truncated: bool,
}

fn issue_entries(
    client: &Client,
    request: &WeekRequest,
    key: &IssueKey,
    issue: &Issue,
) -> Result<IssueHours, String> {
    let worklog = Request::Worklog {
        key,
        max_results: WORKLOG_LIMIT,
    };
    let worklogs: Worklogs = client.json(&format!("worklog {key}"), request.base, &worklog)?;
    let count = worklogs.worklogs.len();
    let truncated = u32::try_from(count).is_ok_and(|n| n >= WORKLOG_LIMIT)
        || worklogs.total.is_some_and(|total| total > count as u64);
    let summary = issue.fields.summary.clone().unwrap_or_default();
    let mut entries = Vec::new();
    for (index, worklog) in worklogs.worklogs.iter().enumerate() {
        let mine = worklog
            .author
            .as_ref()
            .and_then(|a| a.account_id.as_deref())
            == Some(request.me);
        let started = worklog.started.as_deref().and_then(parse_timestamp);
        let Some(started) = started.filter(|_| mine) else {
            continue;
        };
        let day = request.local.day(started);
        if day < request.monday || day > request.monday.saturating_add(6) {
            continue;
        }
        let unique = worklog.id.clone().unwrap_or_else(|| index.to_string());
        entries.push(HourEntry {
            id: format!("{key}#{unique}"),
            key: key.to_string(),
            summary: summary.clone(),
            started,
            seconds: worklog.seconds.unwrap_or(0),
        });
    }
    Ok(IssueHours { entries, truncated })
}
