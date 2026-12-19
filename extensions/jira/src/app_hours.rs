//! Opening and moving the weekly timesheet.

use crate::app::App;
use crate::endpoints::Request;
use crate::hours::{self, WeekRequest};
use crate::model::Myself;
use crate::state::View;
use crate::time::monday_of;

impl App {
    fn ensure_me(&mut self) -> Result<String, String> {
        if let Some(me) = &self.me {
            return Ok(me.clone());
        }
        let base = self.settings.base()?;
        let me: Myself = self.client.json("myself", base, &Request::Myself)?;
        self.me = Some(me.account_id.clone());
        Ok(me.account_id)
    }

    pub(crate) fn this_monday(&self) -> i64 {
        monday_of(self.local().today())
    }

    pub(crate) fn open_week(&mut self, monday: i64) -> Result<(), String> {
        let me = self.ensure_me()?;
        let request = WeekRequest {
            base: self.settings.base()?,
            me: &me,
            local: self.local(),
            monday,
        };
        let week = hours::fetch(&self.client, &request)?;
        self.hours.monday = monday;
        self.hours.entries = week.entries;
        self.hours.notes = week.notes;
        self.hours.loaded = true;
        self.hours.stale = false;
        self.hours.error = None;
        self.view = View::Hours;
        Ok(())
    }

    /// Moves the shown week by `weeks`; only meaningful while the timesheet is open.
    pub(crate) fn shift_week(&mut self, weeks: i64) -> Result<(), String> {
        if !matches!(self.view, View::Hours) {
            return Ok(());
        }
        self.open_week(self.hours.monday.saturating_add(7 * weeks))
    }
}
