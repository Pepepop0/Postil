//! Changes to one task: complete, delete, deadline, priority, color, repeat, and undo.

use postil_sdk::{Button, Notice};

use super::{App, Undo};
use crate::date::Local;
use crate::ids;
use crate::labels::date_label;
use crate::palette;
use crate::repeat;
use crate::task::{REPEATS, Repeat, Task};

impl App {
    pub(crate) fn notify_user(&mut self, text: impl Into<String>) {
        self.notice = Some(Notice {
            text: text.into(),
            action: None,
        });
    }

    fn notify_with_undo(&mut self, text: String, undo: Undo) {
        self.undo = Some(undo);
        self.notice = Some(Notice {
            text,
            action: Some(Button {
                id: ids::UNDO.to_owned(),
                label: "Desfazer".to_owned(),
                active: false,
                color: None,
                drop_target: false,
            }),
        });
    }

    /// Runs one action on a task, whether it came from a row menu or the detail card.
    pub(crate) fn apply(&mut self, id: &str, action: &str) -> Result<(), String> {
        match action {
            ids::COMPLETE => self.toggle(id),
            ids::DELETE => self.delete(id),
            ids::EVENT => self.edit(id, |task, _| task.event = !task.event),
            _ => self.apply_field(id, action),
        }
    }

    /// The `kind:value` actions that set one field. Unknown values change nothing.
    fn apply_field(&mut self, id: &str, action: &str) -> Result<(), String> {
        if let Some(value) = action.strip_prefix(ids::DATE_PREFIX) {
            return self.edit(id, |task, local| set_date(task, value, local));
        }
        if let Some(value) = action.strip_prefix(ids::PRIORITY_PREFIX) {
            let level = value.parse().ok().filter(|level| (1..=4).contains(level));
            return self.edit(id, |task, _| task.priority = level.unwrap_or(task.priority));
        }
        if let Some(value) = action.strip_prefix(ids::COLOR_PREFIX) {
            let color = match value {
                ids::NONE => Some(None),
                color if palette::is_color(color) => Some(Some(color.to_owned())),
                _ => None,
            };
            return self.edit(id, |task, _| {
                task.color = color.unwrap_or_else(|| task.color.clone());
            });
        }
        if let Some(value) = action.strip_prefix(ids::REPEAT_PREFIX) {
            let kind = REPEATS.into_iter().find(|repeat| repeat.id() == value);
            return self.edit(id, |task, local| set_repeat(task, kind, local));
        }
        Ok(())
    }

    /// Changes the task and saves. Unknown ids are ignored.
    pub(crate) fn edit(
        &mut self,
        id: &str,
        change: impl FnOnce(&mut Task, Local),
    ) -> Result<(), String> {
        let local = self.local;
        let Some(task) = self.store.get_mut(id) else {
            return Ok(());
        };
        change(task, local);
        self.persist()
    }

    /// Completes a pending task or reopens a finished one.
    pub(crate) fn toggle(&mut self, id: &str) -> Result<(), String> {
        let local = self.local;
        let Some(index) = self.store.position(id) else {
            return Ok(());
        };
        let before = self.store.tasks[index].clone();
        let task = &mut self.store.tasks[index];
        if task.done {
            task.reopen();
            return self.persist();
        }
        let text = match task.complete(local) {
            Some(next) => format!("Feita! Próxima: {}", date_label(next, task.time, local)),
            None => "Tarefa concluída".to_owned(),
        };
        self.notify_with_undo(
            text,
            Undo {
                task: before,
                index,
            },
        );
        self.persist()
    }

    pub(crate) fn delete(&mut self, id: &str) -> Result<(), String> {
        let Some((task, index)) = self.store.remove(id) else {
            return Ok(());
        };
        if self.ui.selected.as_deref() == Some(id) {
            self.ui.selected = None;
        }
        self.notify_with_undo("Tarefa apagada".to_owned(), Undo { task, index });
        self.persist()
    }

    /// Puts back what the last complete or delete changed.
    pub(crate) fn undo(&mut self) -> Result<(), String> {
        let Some(Undo { task, index }) = self.undo.take() else {
            return Ok(());
        };
        self.store.restore(task, index);
        self.persist()
    }
}

fn set_date(task: &mut Task, shortcut: &str, local: Local) {
    use ids::{NEXT_WEEK, NONE, TODAY, TOMORROW, WEEKEND};
    let today = local.today();
    task.date = match shortcut {
        TODAY => Some(today),
        TOMORROW => Some(today.plus_days(1)),
        WEEKEND => Some(today.next_weekday(7)),
        NEXT_WEEK => Some(today.plus_days(1).next_weekday(2)),
        NONE => None,
        _ => task.date,
    };
    if task.date.is_none() {
        task.time = None;
        task.reminders.clear();
    }
}

fn set_repeat(task: &mut Task, kind: Option<Repeat>, local: Local) {
    task.repeat = kind;
    if kind.is_some() && task.date.is_none() {
        task.date = Some(repeat::start_date(task, local.today()));
    }
}
