//! The task record and its own rules: times, past events, completion and ordering.

use serde::{Deserialize, Serialize};

use crate::date::{Date, Hm, Local};
use crate::repeat;

pub const NO_PRIORITY: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Repeat {
    #[serde(rename = "diario")]
    Daily,
    #[serde(rename = "uteis")]
    Weekdays,
    #[serde(rename = "semanal")]
    Weekly,
    #[serde(rename = "mensal")]
    Monthly,
}

pub const REPEATS: [Repeat; 4] = [
    Repeat::Daily,
    Repeat::Weekdays,
    Repeat::Weekly,
    Repeat::Monthly,
];

impl Repeat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Daily => "Todo dia",
            Self::Weekdays => "Dias úteis",
            Self::Weekly => "Toda semana",
            Self::Monthly => "Todo mês",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Daily => "diario",
            Self::Weekdays => "uteis",
            Self::Weekly => "semanal",
            Self::Monthly => "mensal",
        }
    }
}

fn default_priority() -> u8 {
    NO_PRIORITY
}

fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default = "default_priority")]
    pub priority: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<Hm>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminders: Vec<Hm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<Repeat>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub event: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub done: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done_at: Option<u64>,
    #[serde(default)]
    pub created: u64,
}

impl Task {
    pub fn new(id: String, title: String, created: u64) -> Self {
        Self {
            id,
            title,
            description: String::new(),
            priority: NO_PRIORITY,
            date: None,
            time: None,
            reminders: Vec::new(),
            repeat: None,
            event: false,
            color: None,
            done: false,
            done_at: None,
            created,
        }
    }

    /// `time` joined with `reminders`, without repeats, ascending.
    pub fn times(&self) -> Vec<Hm> {
        let mut times: Vec<Hm> = self
            .time
            .into_iter()
            .chain(self.reminders.clone())
            .collect();
        times.sort();
        times.dedup();
        times
    }

    /// The date the task counts for: an overdue repeating task due today is pulled to today.
    pub fn effective_date(&self, today: Date) -> Option<Date> {
        let date = self.date?;
        let pulled = self.repeat.is_some() && date < today && repeat::repeats_on(self, today);
        Some(if pulled { today } else { date })
    }

    /// An event in the past without repeat leaves the pending lists.
    pub fn is_past_event(&self, today: Date) -> bool {
        self.event && self.repeat.is_none() && self.date.is_some_and(|date| date < today)
    }

    pub fn is_pending(&self, today: Date) -> bool {
        !self.done && !self.is_past_event(today)
    }

    /// Orders by effective date, time, priority, then creation.
    pub fn sort_key(&self, today: Date) -> impl Ord + use<> {
        let date = self.effective_date(today);
        (
            date.is_none(),
            date,
            self.time.is_none(),
            self.time,
            self.priority,
            self.created,
        )
    }

    /// Completes the task. A repeating one stays open and jumps to its next date, which is returned.
    pub fn complete(&mut self, local: Local) -> Option<Date> {
        let today = local.today();
        if self.repeat.is_none() {
            self.done = true;
            self.done_at = Some(local.now);
            return None;
        }
        let base = self
            .effective_date(today)
            .map_or(today, |date| date.max(today));
        let next = repeat::next_after(self, base);
        self.date = Some(next);
        self.done = false;
        self.done_at = None;
        Some(next)
    }

    pub fn reopen(&mut self) {
        self.done = false;
        self.done_at = None;
    }
}
