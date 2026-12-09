//! The current user's worklogs for one week: fetched issue by issue, read-only.

use crate::client::Client;
use crate::endpoints::{self, Search};
use crate::jql;
use crate::key::IssueKey;
use crate::model::{Issue, SearchPage, Worklogs};
use crate::state::HourEntry;
use crate::time::{Local, parse_timestamp, ymd};

const WEEK_ISSUES: u32 = 50;
const WORKLOG_LIMIT: u32 = 1000;

pub struct WeekRequest<'a> {
    pub base: &'a str,
    pub me: &'a str,
    pub local: Local,
    /// Local day number of the Monday.
    pub monday: i64,
}

pub fn fetch(client: &Client, request: &WeekRequest) -> Result<Vec<HourEntry>, String> {
    let query = jql::week_worklogs(&ymd(request.monday), &ymd(request.monday + 6));
    let url = endpoints::search(
        request.base,
        &Search {
            jql: &query,
            fields: "summary",
            max_results: WEEK_ISSUES,
            page_token: None,
        },
    );
    let page: SearchPage = client.json("search", &url)?;
    let mut entries = Vec::new();
    for issue in &page.issues {
        let Some(key) = IssueKey::parse(&issue.key) else {
            continue;
        };
        let target = IssueWeek {
            request,
            key: &key,
            issue,
        };
        entries.extend(issue_entries(client, &target)?);
    }
    Ok(entries)
}

struct IssueWeek<'a> {
    request: &'a WeekRequest<'a>,
    key: &'a IssueKey,
    issue: &'a Issue,
}

fn issue_entries(client: &Client, target: &IssueWeek) -> Result<Vec<HourEntry>, String> {
    let IssueWeek {
        request,
        key,
        issue,
    } = target;
    let url = endpoints::worklog(request.base, key, WORKLOG_LIMIT);
    let worklogs: Worklogs = client.json(&format!("worklog {key}"), &url)?;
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
        if day < request.monday || day > request.monday + 6 {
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
    Ok(entries)
}
