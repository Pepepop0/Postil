//! Writing worklogs: one POST per day, in sequence, and the notice that reports the result.
//! The notice carries Jira's `errorMessages`/`errors` text only, never the raw response.

use std::collections::BTreeMap;
use std::mem;

use serde::Deserialize;
use serde_json::{Value, json};

use crate::app::App;
use crate::client::status_text;
use crate::endpoints::{Api, Request};
use crate::form::days_text;
use crate::key::IssueKey;
use crate::state::View;
use crate::time::{Local, format_duration};

const MAX_MESSAGE_CHARS: usize = 200;
const UNCERTAIN: &str = "o apontamento pode ter sido gravado; confira no Jira antes de repetir";
const BASE_WITH_PATH: &str =
    "para apontar horas, base_url deve ser só https://site.atlassian.net, sem caminho";
const DEFAULT_START_HOUR_SECS: u64 = 9 * 3600;

/// What to log on each of the days.
pub struct Batch<'a> {
    pub key: &'a IssueKey,
    pub secs: u64,
    pub comment: &'a str,
}

pub struct Outcome {
    pub done: Vec<i64>,
    pub failed: Vec<i64>,
    /// Why the first failed day failed.
    pub message: String,
}

#[derive(Default, Deserialize)]
struct JiraError {
    #[serde(default, rename = "errorMessages")]
    messages: Vec<String>,
    #[serde(default)]
    errors: BTreeMap<String, String>,
}

fn truncate(text: &str) -> String {
    text.chars().take(MAX_MESSAGE_CHARS).collect()
}

/// Jira's own message for a rejected request, else the status text.
fn failure_message(status: u16, body: &[u8]) -> String {
    let error: JiraError = serde_json::from_slice(body).unwrap_or_default();
    let lines: Vec<String> = error
        .messages
        .into_iter()
        .chain(error.errors.into_values())
        .collect();
    if lines.is_empty() {
        return truncate(&status_text(status));
    }
    truncate(&lines.join("; "))
}

/// `write_paths` only matches paths from the site root, so a base url with a path cannot write.
fn has_path(base: &str) -> bool {
    let rest = base.split_once("://").map_or(base, |(_, rest)| rest);
    rest.split_once('/')
        .is_some_and(|(_, path)| !path.is_empty())
}

fn comment_field(api: Api, comment: &str) -> Value {
    match api {
        Api::V2 => json!(comment),
        Api::V3 => json!({
            "type": "doc",
            "version": 1,
            "content": [{
                "type": "paragraph",
                "content": [{ "type": "text", "text": comment }],
            }],
        }),
    }
}

fn body(api: Api, batch: &Batch, started: &str) -> Vec<u8> {
    let mut payload = json!({ "timeSpentSeconds": batch.secs, "started": started });
    if !batch.comment.trim().is_empty() {
        payload["comment"] = comment_field(api, batch.comment.trim());
    }
    payload.to_string().into_bytes()
}

/// Today: `now - duration`, never in the future nor before midnight; other days: 09:00.
fn started_secs(local: &Local, day: i64, secs: u64) -> u64 {
    let start = local.day_start(day);
    if day == local.today() {
        return local.now.saturating_sub(secs).max(start);
    }
    start.saturating_add(DEFAULT_START_HOUR_SECS)
}

fn notice_text(batch: &Batch, outcome: &Outcome) -> String {
    if outcome.failed.is_empty() {
        return format!(
            "Apontado {} × {} em {}",
            format_duration(batch.secs),
            days_text(outcome.done.len()),
            batch.key
        );
    }
    format!("{} falharam: {}", outcome.failed.len(), outcome.message)
}

impl App {
    fn post_day(&self, base: &str, batch: &Batch, day: i64) -> Result<(), String> {
        if has_path(base) {
            return Err(BASE_WITH_PATH.to_owned());
        }
        let api = Api::for_base(base);
        let local = self.local();
        let started = local.started_text(started_secs(&local, day, batch.secs));
        let request = Request::WorklogPost {
            key: batch.key,
            api,
        };
        let label = format!("worklog {}", batch.key);
        let payload = body(api, batch, &started);
        // A transport error may come after Jira stored the worklog: the result is unknown.
        let response = self
            .client
            .post(&label, base, &request, &payload)
            .map_err(|_| UNCERTAIN.to_owned())?;
        if (200..300).contains(&response.status) {
            return Ok(());
        }
        Err(failure_message(response.status, &response.body))
    }

    fn log_days(&self, batch: &Batch, days: &[i64]) -> Outcome {
        let mut outcome = Outcome {
            done: Vec::new(),
            failed: Vec::new(),
            message: String::new(),
        };
        for &day in days {
            let result = self
                .settings
                .base()
                .map_err(|error| error.to_owned())
                .and_then(|base| self.post_day(base, batch, day));
            match result {
                Ok(()) => outcome.done.push(day),
                Err(message) => {
                    if outcome.failed.is_empty() {
                        outcome.message = message;
                    }
                    outcome.failed.push(day);
                }
            }
        }
        outcome
    }

    /// Reports the result; after a success the detail shown is reloaded and the weekly
    /// sheet is marked to reload.
    fn finish_log(
        &mut self,
        key: &IssueKey,
        outcome: &Outcome,
        notice: String,
    ) -> Result<(), String> {
        self.notice = Some(notice);
        if outcome.done.is_empty() {
            return Ok(());
        }
        self.hours.stale = true;
        match &self.view {
            View::Detail(detail) if &detail.key == key => self.refresh_detail(),
            _ => Ok(()),
        }
    }

    /// The form's submit: the form is emptied before sending; days that fail stay selected
    /// and get their duration and comment back, so a retry repeats only them.
    pub(crate) fn submit_form(&mut self) -> Result<(), String> {
        let View::Detail(detail) = &mut self.view else {
            return Ok(());
        };
        let Some(secs) = detail.form.seconds().filter(|_| detail.form.ready()) else {
            return Ok(());
        };
        let key = detail.key.clone();
        let days: Vec<i64> = detail.form.days.iter().copied().collect();
        let duration = mem::take(&mut detail.form.duration);
        let comment = mem::take(&mut detail.form.comment);
        let batch = Batch {
            key: &key,
            secs,
            comment: &comment,
        };
        let outcome = self.log_days(&batch, &days);
        let notice = notice_text(&batch, &outcome);
        if let View::Detail(detail) = &mut self.view {
            for day in &outcome.done {
                detail.form.days.remove(day);
            }
            if !outcome.failed.is_empty() {
                detail.form.duration = duration;
                detail.form.comment = comment;
            }
        }
        self.finish_log(&key, &outcome, notice)
    }

    /// A list row's quick log: one POST for today, no comment.
    pub(crate) fn quick_log(&mut self, key: &str, secs: u64) -> Result<(), String> {
        let key = IssueKey::parse(key).ok_or_else(|| format!("invalid issue key {key}"))?;
        let batch = Batch {
            key: &key,
            secs,
            comment: "",
        };
        let outcome = self.log_days(&batch, &[self.local().today()]);
        let notice = notice_text(&batch, &outcome);
        self.finish_log(&key, &outcome, notice)
    }
}
