//! Opening and refreshing the issue detail.

use crate::app::App;
use crate::client::Client;
use crate::endpoints;
use crate::key::IssueKey;
use crate::model::{Comments, Issue, Worklogs};
use crate::state::{DetailData, DetailState, Tab, View};

const DETAIL_WORKLOGS: u32 = 50;

fn fetch(client: &Client, base: &str, key: &IssueKey) -> Result<DetailData, String> {
    let issue: Issue = client.json(&format!("issue {key}"), &endpoints::issue(base, key))?;
    let comments: Comments =
        client.json(&format!("comments {key}"), &endpoints::comments(base, key))?;
    let worklog_url = endpoints::worklog(base, key, DETAIL_WORKLOGS);
    let worklogs: Worklogs = client.json(&format!("worklog {key}"), &worklog_url)?;
    Ok(DetailData {
        issue,
        comments: comments.comments,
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

    pub(crate) fn go_back(&mut self) {
        if let View::Detail(detail) = &self.view {
            self.view = match detail.origin {
                Tab::Hours => View::Hours,
                Tab::List => View::List,
            };
        }
    }
}
