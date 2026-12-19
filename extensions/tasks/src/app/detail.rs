//! The detail screen: editing one task, with the same parser as quick add.

use super::{App, Detail, Screen};
use crate::date::Hm;
use crate::ids;
use crate::labels::date_label;
use crate::quickadd::parse;
use crate::task::Task;

const BAD_DATE: &str = "Não entendi a data";
const BAD_TIME: &str = "Não entendi a hora (use 15:00, 15h ou 15h30)";
const BAD_REMINDERS: &str = "Não entendi os horários (ex.: 10h, 12h30)";

impl Detail {
    pub fn of(task: &Task) -> Self {
        Self {
            id: task.id.clone(),
            title: task.title.clone(),
            date: String::new(),
            time: task.time.map(|time| time.to_string()).unwrap_or_default(),
            reminders: String::new(),
            editing: true,
        }
    }
}

impl App {
    fn detail_mut(&mut self) -> Option<&mut Detail> {
        match &mut self.screen {
            Screen::Detail(detail) => Some(detail),
            Screen::List => None,
        }
    }

    fn detail_id(&self) -> Option<String> {
        match &self.screen {
            Screen::Detail(detail) => Some(detail.id.clone()),
            Screen::List => None,
        }
    }

    /// Back to the list, with the capture input focused for the next task.
    fn back(&mut self) {
        self.screen = Screen::List;
        self.ui.focus_capture = true;
    }

    pub(super) fn detail_action(&mut self, action: &str) -> Result<(), String> {
        let Some(id) = self.detail_id() else {
            return Ok(());
        };
        match action {
            ids::BACK => self.back(),
            ids::PREVIOUS => return self.step(&id, -1),
            ids::NEXT => return self.step(&id, 1),
            ids::TOGGLE_EDIT => {
                if let Some(detail) = self.detail_mut() {
                    detail.editing = !detail.editing;
                }
            }
            ids::COMPLETE | ids::DELETE => {
                let result = self.apply(&id, action);
                self.back();
                return result;
            }
            _ => return self.detail_change(&id, action),
        }
        Ok(())
    }

    fn detail_change(&mut self, id: &str, action: &str) -> Result<(), String> {
        if let Some(time) = action.strip_prefix(ids::REMINDER_REMOVE_PREFIX) {
            let time = Hm::try_from(time.to_owned())?;
            self.edit(id, |task, _| remove_reminder(task, time))?;
        } else {
            self.apply(id, action)?;
        }
        self.sync_drafts();
        Ok(())
    }

    /// Opens the previous or next task of the current view.
    fn step(&mut self, id: &str, step: isize) -> Result<(), String> {
        let ids = self.visible_ids();
        let Some(at) = ids.iter().position(|visible| visible == id) else {
            return Ok(());
        };
        match ids.get(at.wrapping_add_signed(step)) {
            Some(target) => self.open(target),
            None => Ok(()),
        }
    }

    /// Refreshes the time input from the task after a change that may have moved it.
    fn sync_drafts(&mut self) {
        let Some(id) = self.detail_id() else {
            return;
        };
        let Some(task) = self.store.get(&id) else {
            return self.back();
        };
        let time = task.time.map(|time| time.to_string()).unwrap_or_default();
        if let Some(detail) = self.detail_mut() {
            detail.time = time;
            detail.date.clear();
            detail.reminders.clear();
        }
    }

    pub(super) fn detail_input_changed(&mut self, name: &str, value: String) -> Result<(), String> {
        let Some(detail) = self.detail_mut() else {
            return Ok(());
        };
        let id = detail.id.clone();
        match name {
            ids::INPUT_TITLE => {
                detail.title.clone_from(&value);
                let title = value.trim().to_owned();
                if title.is_empty() {
                    return Ok(());
                }
                return self.edit(&id, |task, _| task.title = title);
            }
            ids::INPUT_DATE => detail.date = value,
            ids::INPUT_TIME => detail.time = value,
            ids::INPUT_REMINDERS => detail.reminders = value,
            _ => {}
        }
        Ok(())
    }

    pub(super) fn detail_input_submitted(&mut self, name: &str, value: &str) -> Result<(), String> {
        let Some(id) = self.detail_id() else {
            return Ok(());
        };
        match name {
            ids::INPUT_DATE => self.submit_date(&id, value)?,
            ids::INPUT_TIME => self.submit_time(&id, value)?,
            ids::INPUT_REMINDERS => self.submit_reminders(&id, value)?,
            _ => {}
        }
        self.sync_drafts();
        Ok(())
    }

    /// `Outra data`: any date the quick-add parser understands, optionally with a time.
    fn submit_date(&mut self, id: &str, text: &str) -> Result<(), String> {
        let parsed = parse(text, self.local);
        let Some(date) = parsed.date else {
            self.notify_user(BAD_DATE);
            return Ok(());
        };
        let local = self.local;
        self.edit(id, |task, _| {
            task.date = Some(date);
            task.time = parsed.time.or(task.time);
        })?;
        let time = self.store.get(id).and_then(|task| task.time);
        self.notify_user(format!("Prazo: {}", date_label(date, time, local)));
        Ok(())
    }

    /// `Hora`: empty clears it; a bare number is an hour. Without a date the task gets one.
    fn submit_time(&mut self, id: &str, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return self.edit(id, |task, _| task.time = None);
        }
        let all_digits = text.chars().all(|c| c.is_ascii_digit());
        let parsed = parse(
            &if all_digits {
                format!("{text}h")
            } else {
                text.to_owned()
            },
            self.local,
        );
        let Some(time) = parsed.time else {
            self.notify_user(BAD_TIME);
            return Ok(());
        };
        self.edit(id, |task, _| {
            task.time = Some(time);
            task.date = task.date.or(parsed.date);
        })
    }

    /// `Lembretes`: `10h, 12h30` are added to the task's times.
    fn submit_reminders(&mut self, id: &str, text: &str) -> Result<(), String> {
        let parsed = parse(&format!("x às {}", text.replace(',', " e ")), self.local);
        let added: Vec<Hm> = match (parsed.reminders.is_empty(), parsed.time) {
            (false, _) => parsed.reminders,
            (true, Some(time)) => vec![time],
            (true, None) => {
                self.notify_user(BAD_REMINDERS);
                return Ok(());
            }
        };
        let today = self.local.today();
        self.edit(id, |task, _| add_reminders(task, added, today))
    }

    pub(super) fn on_description(&mut self, text: &str) -> Result<(), String> {
        let Some(id) = self.detail_id() else {
            return Ok(());
        };
        self.edit(&id, |task, _| task.description = text.to_owned())
    }
}

/// Merges `added` into the task's times; the main time and the date are filled when missing.
fn add_reminders(task: &mut Task, added: Vec<Hm>, today: crate::date::Date) {
    let mut all = task.reminders.clone();
    all.extend(task.time.filter(|_| task.reminders.is_empty()));
    all.extend(added);
    all.sort();
    all.dedup();
    task.time = task.time.or_else(|| all.first().copied());
    task.date = task.date.or(Some(today));
    task.reminders = all;
}

/// Drops a time; the extra list survives only while it still holds more than one.
fn remove_reminder(task: &mut Task, time: Hm) {
    let rest: Vec<Hm> = task
        .reminders
        .iter()
        .copied()
        .filter(|other| *other != time)
        .collect();
    if task.time == Some(time) {
        task.time = rest.first().copied();
    }
    task.reminders = if rest.len() > 1 { rest } else { Vec::new() };
}
