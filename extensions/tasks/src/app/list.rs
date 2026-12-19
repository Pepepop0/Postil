//! The list screen: views, selection, quick add and keyboard actions.

use super::{App, Detail, Screen};
use crate::ids;
use crate::labels::date_label;
use crate::quickadd::{self, Parsed};
use crate::repeat;
use crate::task::Task;
use crate::views::{self, View};

const DEFAULT_TITLE: &str = "Nova tarefa";

impl App {
    /// Task ids in the order the current view shows them.
    pub(crate) fn visible_ids(&self) -> Vec<String> {
        let options = views::Options {
            completed_in_today: self.settings.completed_in_today,
        };
        views::build(&self.store.tasks, self.ui.view, self.local, options)
            .into_iter()
            .flat_map(|group| group.tasks)
            .map(|task| task.id.clone())
            .collect()
    }

    pub(super) fn list_action(&mut self, id: &str) -> Result<(), String> {
        if let Some(view) = id.strip_prefix(ids::VIEW_PREFIX).and_then(View::from_id) {
            self.ui.view = view;
            return Ok(());
        }
        match id {
            ids::FOCUS_CAPTURE => self.ui.focus_capture = true,
            ids::SELECT_UP => self.select(-1),
            ids::SELECT_DOWN => self.select(1),
            ids::ESCAPE => self.ui.selected = None,
            ids::OPEN_SELECTED => return self.with_selected(|app, id| app.open(id)),
            ids::COMPLETE_SELECTED => return self.with_selected(|app, id| app.toggle(id)),
            ids::DELETE_SELECTED => return self.with_selected(|app, id| app.delete(id)),
            _ => {}
        }
        Ok(())
    }

    fn with_selected(
        &mut self,
        action: impl FnOnce(&mut Self, &str) -> Result<(), String>,
    ) -> Result<(), String> {
        match self.ui.selected.clone() {
            Some(id) => action(self, &id),
            None => Ok(()),
        }
    }

    /// Moves the selection by `step` rows, starting from the first row when nothing is selected.
    fn select(&mut self, step: isize) {
        let ids = self.visible_ids();
        let current = self
            .ui
            .selected
            .as_ref()
            .and_then(|selected| ids.iter().position(|id| id == selected));
        let next = match current {
            Some(at) => at
                .saturating_add_signed(step)
                .min(ids.len().saturating_sub(1)),
            None => 0,
        };
        self.ui.selected = ids.get(next).cloned();
    }

    pub(super) fn list_input_changed(&mut self, name: &str, value: String) -> Result<(), String> {
        if name == ids::INPUT_CAPTURE {
            self.ui.capture = value;
        }
        Ok(())
    }

    pub(super) fn list_input_submitted(&mut self, name: &str, value: &str) -> Result<(), String> {
        if name != ids::INPUT_CAPTURE {
            return Ok(());
        }
        self.ui.capture = String::new();
        self.add(value)
    }

    pub(crate) fn open(&mut self, id: &str) -> Result<(), String> {
        let Some(task) = self.store.get(id) else {
            return Ok(());
        };
        self.screen = Screen::Detail(Detail::of(task));
        self.ui.selected = Some(id.to_owned());
        Ok(())
    }

    /// Adds a task from quick-add text. Under Hoje and Agenda a task without date or repeat
    /// is for today; from Concluídas the list switches to Todas so the new task shows.
    fn add(&mut self, text: &str) -> Result<(), String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(());
        }
        let local = self.local;
        let parsed = quickadd::parse(text, local);
        let id = self.store.new_id(local.now);
        let mut task = task_from(id, parsed, local.now);
        let today_view = matches!(self.ui.view, View::Today | View::Agenda);
        if today_view && task.date.is_none() && task.repeat.is_none() {
            task.date = Some(local.today());
        }
        if task.repeat.is_some() && task.date.is_none() {
            task.date = Some(repeat::start_date(&task, local.today()));
        }
        let when = task
            .date
            .map(|date| format!(" · {}", date_label(date, task.time, local)));
        let text = format!("Tarefa criada: {}{}", task.title, when.unwrap_or_default());
        self.store.tasks.push(task);
        if self.ui.view == View::Done {
            self.ui.view = View::All;
        }
        self.notify_user(text);
        self.persist()
    }
}

fn task_from(id: String, parsed: Parsed, now: u64) -> Task {
    let title = Some(parsed.title).filter(|title| !title.is_empty());
    let mut task = Task::new(id, title.unwrap_or_else(|| DEFAULT_TITLE.to_owned()), now);
    task.priority = parsed.priority;
    task.date = parsed.date;
    task.time = parsed.time;
    task.reminders = parsed.reminders;
    task.repeat = parsed.repeat;
    task.color = parsed.color;
    task
}
