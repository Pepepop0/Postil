//! Opening and refreshing the issue detail.

use crate::app::App;
use crate::client::Client;
use crate::endpoints::Request;
use crate::form::WorklogForm;
use crate::key::IssueKey;
use crate::model::{Comments, Issue, Worklogs};
use crate::state::{DetailData, DetailState, Tab, View};

const DETAIL_WORKLOGS: u32 = 50;

fn fetch(client: &Client, base: &str, key: &IssueKey) -> Result<DetailData, String> {
    let issue: Issue = client.json(&format!("issue {key}"), base, &Request::Issue(key))?;
    let comments: Comments =
        client.json(&format!("comments {key}"), base, &Request::Comments(key))?;
    let request = Request::Worklog {
        key,
        max_results: DETAIL_WORKLOGS,
    };
    let worklogs: Worklogs = client.json(&format!("worklog {key}"), base, &request)?;
    Ok(DetailData {
        issue,
        comments: comments.comments,
        worklog_total: worklogs.total,
        worklogs: worklogs.worklogs,
    })
}

impl App {
    /// `id` is an issue key, or `KEY#worklog` for a timesheet row.
    pub(crate) fn open_detail(&mut self, id: &str) -> Result<(), String> {
        let raw = id.split('#').next().unwrap_or(id);
        let key = IssueKey::parse(raw).ok_or_else(|| format!("invalid issue key {raw}"))?;
        let data = fetch(&self.client, self.settings.base()?, &key)?;
        let origin = match self.view {
            View::Hours => Tab::Hours,
            _ => Tab::List,
        };
        self.view = View::Detail(Box::new(DetailState {
            key,
            origin,
            data,
            form: WorklogForm::new(self.local().today()),
            error: None,
        }));
        Ok(())
    }

    pub(crate) fn refresh_detail(&mut self) -> Result<(), String> {
        let View::Detail(detail) = &self.view else {
            return Ok(());
        };
        let data = fetch(&self.client, self.settings.base()?, &detail.key)?;
        if let View::Detail(detail) = &mut self.view {
            detail.data = data;
            detail.error = None;
        }
        Ok(())
    }

    /// Back to the list or the timesheet; the sheet reloads if a worklog was written since.
    pub(crate) fn go_back(&mut self) -> Result<(), String> {
        let View::Detail(detail) = &self.view else {
            return Ok(());
        };
        match detail.origin {
            Tab::Hours if self.hours.stale => return self.open_week(self.hours.monday),
            Tab::Hours => self.view = View::Hours,
            Tab::List => self.view = View::List,
        }
        Ok(())
    }
}
