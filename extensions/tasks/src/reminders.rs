//! Desktop reminders and the morning summary. Only fire while Postil runs: the extension
//! is not resident. What was already notified lives in `reminders.json`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::date::{Date, Hm, Local};
use crate::labels::date_label;
use crate::palette::priority_name;
use crate::ports::{Notifier, Storage};
use crate::task::{NO_PRIORITY, Task};
use crate::views::{due_count, late_count};

const FILE: &str = "reminders.json";
/// A reminder older than this is not fired late.
const WINDOW_SECS: i64 = 6 * 3600;
/// How long a notified key is remembered.
const KEEP_SECS: u64 = 2 * 86_400;
const SUMMARY_FROM_HOUR: u32 = 8;

/// What the checks need besides the tasks.
#[derive(Debug, Clone, Copy)]
pub struct Rules {
    pub local: Local,
    pub lead_minutes: u32,
    pub morning_summary: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Reminders {
    /// `id@AAAA-MM-DD HH:MM` to the Unix time it was notified.
    #[serde(default)]
    notified: BTreeMap<String, u64>,
    #[serde(default)]
    summary_day: Option<Date>,
}

struct Due {
    key: String,
    title: String,
    body: String,
}

impl Reminders {
    /// A missing file is empty; an unreadable one is empty too, with a warning.
    pub fn load(storage: &dyn Storage) -> Result<(Self, Option<String>), String> {
        let Some(bytes) = storage.read(FILE)? else {
            return Ok((Self::default(), None));
        };
        match serde_json::from_slice(&bytes) {
            Ok(state) => Ok((state, None)),
            Err(error) => Ok((
                Self::default(),
                Some(format!("{FILE} ilegível ({error}); recomeçando")),
            )),
        }
    }

    pub fn save(&self, storage: &dyn Storage) -> Result<(), String> {
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        storage.write(FILE, &bytes)
    }

    /// Fires what is due and not yet notified. Returns whether the state changed.
    pub fn check(&mut self, tasks: &[Task], rules: Rules, notifier: &dyn Notifier) -> bool {
        let before = self.notified.len();
        self.notified
            .retain(|_, at| rules.local.now.saturating_sub(*at) < KEEP_SECS);
        let mut changed = self.notified.len() != before;
        for due in due_reminders(tasks, rules) {
            if self.notified.contains_key(&due.key) {
                continue;
            }
            if notifier.notify(&due.title, &due.body).is_ok() {
                self.notified.insert(due.key, rules.local.now);
                changed = true;
            }
        }
        self.summarize(tasks, rules, notifier) || changed
    }

    /// Once per local day, from 08:00: how many tasks are due. The day is marked even with
    /// nothing to say; a failed notification is retried.
    fn summarize(&mut self, tasks: &[Task], rules: Rules, notifier: &dyn Notifier) -> bool {
        let today = rules.local.today();
        let early = rules.local.time_now().hour() < SUMMARY_FROM_HOUR;
        if !rules.morning_summary || early || self.summary_day == Some(today) {
            return false;
        }
        let due = due_count(tasks, today);
        if due > 0 {
            let body = summary_text(due, late_count(tasks, today));
            if notifier.notify("Bom dia!", &body).is_err() {
                return false;
            }
        }
        self.summary_day = Some(today);
        true
    }
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn summary_text(due: usize, late: usize) -> String {
    let mut text = format!("{} para hoje", plural(due, "tarefa", "tarefas"));
    if late > 0 {
        text.push_str(&format!(" ({})", plural(late, "atrasada", "atrasadas")));
    }
    text
}

/// One time of one task on its date.
struct Slot {
    date: Date,
    time: Hm,
    /// Unix seconds of the reminder time.
    at: i64,
    /// 1-based position among the task's times, and how many there are.
    index: usize,
    total: usize,
}

/// Reminders inside their window: from `lead` before the time until 6 h after it.
fn due_reminders(tasks: &[Task], rules: Rules) -> Vec<Due> {
    let local = rules.local;
    let now = unix(local.now);
    let lead = i64::from(rules.lead_minutes) * 60;
    let today = local.today();
    let mut due = Vec::new();
    for task in tasks.iter().filter(|task| !task.done) {
        let Some(date) = task.effective_date(today) else {
            continue;
        };
        let times = task.times();
        for (index, time) in times.iter().enumerate() {
            let at = local.instant(date, *time);
            if now < at - lead || now - at >= WINDOW_SECS {
                continue;
            }
            let slot = Slot {
                date,
                time: *time,
                at,
                index: index + 1,
                total: times.len(),
            };
            due.push(Due {
                key: format!("{}@{date} {time}", task.id),
                title: title_of(task),
                body: body_of(task, &slot, local),
            });
        }
    }
    due
}

fn unix(secs: u64) -> i64 {
    i64::try_from(secs).unwrap_or(i64::MAX)
}

fn title_of(task: &Task) -> String {
    let prefix = if task.event { "Evento" } else { "Lembrete" };
    format!("{prefix}: {}", task.title)
}

fn body_of(task: &Task, slot: &Slot, local: Local) -> String {
    let mut parts = vec![date_label(slot.date, Some(slot.time), local)];
    if slot.total > 1 {
        parts.push(format!("lembrete {} de {}", slot.index, slot.total));
    }
    if let Some(repeat) = task.repeat {
        parts.push(repeat.label().to_owned());
    }
    if task.priority < NO_PRIORITY {
        parts.push(priority_name(task.priority).to_owned());
    }
    let text = parts.join(" · ");
    let now = unix(local.now);
    if now < slot.at {
        return format!("Em {} min · {text}", (slot.at - now + 59) / 60);
    }
    text
}
