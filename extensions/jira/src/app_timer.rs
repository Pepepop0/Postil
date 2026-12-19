//! Starting and stopping the timer.

use crate::app::App;
use crate::duration::input_text;
use crate::key::IssueKey;
use crate::state::View;
use crate::timer::{self, Timer};

impl App {
    pub(crate) fn start_timer_from_menu(&mut self, key: &str) -> Result<(), String> {
        let key = IssueKey::parse(key).ok_or_else(|| format!("invalid issue key {key}"))?;
        let issues = &self.list.issues;
        let summary = issues
            .iter()
            .find(|issue| issue.key == key.as_str())
            .and_then(|issue| issue.fields.summary.clone())
            .unwrap_or_default();
        self.start_timer(&key, summary)
    }

    pub(crate) fn start_timer_from_detail(&mut self) -> Result<(), String> {
        let View::Detail(detail) = &self.view else {
            return Ok(());
        };
        let summary = detail.data.issue.fields.summary.clone();
        let key = detail.key.clone();
        self.start_timer(&key, summary.unwrap_or_default())
    }

    /// One timer at a time: starting another is refused with a notice naming the running one.
    fn start_timer(&mut self, key: &IssueKey, summary: String) -> Result<(), String> {
        if !self.settings.timer {
            return Ok(());
        }
        if let Some(running) = &self.timer {
            self.notice = Some(format!("Cronômetro já em andamento em {}", running.key));
            return Ok(());
        }
        let timer = Timer {
            key: key.to_string(),
            summary,
            start: (self.clock)(),
        };
        timer::save(&*self.storage, &timer)?;
        self.notice = Some(format!("Cronômetro iniciado em {key}"));
        self.timer = Some(timer);
        Ok(())
    }

    /// Opens the issue's detail with the worklog form filled with the rounded time and today
    /// selected. If the detail cannot be loaded the timer keeps running.
    pub(crate) fn stop_timer(&mut self) -> Result<(), String> {
        let Some(running) = self.timer.clone() else {
            return Ok(());
        };
        let secs = timer::round_up(running.elapsed((self.clock)()), self.settings.round_minutes);
        self.open_detail(&running.key)?;
        self.timer = None;
        let today = self.local().today();
        if let View::Detail(detail) = &mut self.view {
            detail.form.duration = input_text(secs);
            detail.form.days.insert(today);
        }
        timer::clear(&*self.storage)
    }
}
