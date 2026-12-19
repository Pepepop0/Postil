//! What the extension remembers between events.

use crate::form::WorklogForm;
use crate::jql::Filter;
use crate::key::IssueKey;
use crate::model::{Comment, Issue, Worklog};
use crate::settings::UserFilter;
use crate::time::Local;
use crate::timer::Timer;

pub const MAX_ITEMS: usize = 100;

/// Where the next page of a list starts: search pages use a token, sprint pages an offset.
#[derive(Debug, Clone)]
pub enum Cursor {
    Token(String),
    Offset(u32),
}

#[derive(Debug, Clone)]
pub struct Sprint {
    pub id: u64,
    pub name: String,
}

pub struct Page {
    pub issues: Vec<Issue>,
    pub next: Option<Cursor>,
    pub sprint: Option<Sprint>,
    pub notice: Option<String>,
}

#[derive(Default)]
pub struct ListState {
    pub filter: Filter,
    /// The search text the shown issues were fetched with.
    pub query: String,
    /// What the search input holds; kept so typing never triggers a request.
    pub draft: String,
    pub issues: Vec<Issue>,
    pub next: Option<Cursor>,
    pub sprint: Option<Sprint>,
    /// A line shown after the rows, e.g. that the board has no sprints.
    pub notice: Option<String>,
    pub loaded: bool,
    pub error: Option<String>,
}

impl ListState {
    pub fn apply(&mut self, filter: Filter, query: String, page: Page) {
        self.filter = filter;
        self.query = query;
        self.issues = page.issues;
        self.next = page.next;
        self.sprint = page.sprint;
        self.notice = page.notice;
        self.loaded = true;
        self.error = None;
        self.cap();
    }

    pub fn append(&mut self, page: Page) {
        self.issues.extend(page.issues);
        self.next = page.next;
        self.error = None;
        self.cap();
    }

    fn cap(&mut self) {
        self.issues.truncate(MAX_ITEMS);
    }

    pub fn can_load_more(&self) -> bool {
        self.next.is_some() && self.issues.len() < MAX_ITEMS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    List,
    Hours,
}

pub struct DetailData {
    pub issue: Issue,
    pub comments: Vec<Comment>,
    pub worklogs: Vec<Worklog>,
    /// The issue's worklog count as Jira reports it; larger than `worklogs` when truncated.
    pub worklog_total: Option<u64>,
}

pub struct DetailState {
    pub key: IssueKey,
    pub origin: Tab,
    pub data: DetailData,
    pub form: WorklogForm,
    pub error: Option<String>,
}

pub struct HourEntry {
    pub id: String,
    pub key: String,
    pub summary: String,
    pub started: u64,
    pub seconds: u64,
}

#[derive(Default)]
pub struct HoursState {
    /// Local day number of the Monday of the shown week.
    pub monday: i64,
    pub entries: Vec<HourEntry>,
    /// Why the week may be incomplete (failed or truncated requests).
    pub notes: Vec<String>,
    pub loaded: bool,
    /// A worklog was written since the week was loaded; it reloads when shown again.
    pub stale: bool,
    pub error: Option<String>,
}

pub enum View {
    List,
    Detail(Box<DetailState>),
    Hours,
}

/// The timer as the cards see it.
pub struct TimerView<'a> {
    pub enabled: bool,
    pub running: Option<&'a Timer>,
}

pub struct Ctx<'a> {
    pub timer: TimerView<'a>,
    pub local: Local,
    pub base: &'a str,
    pub goal_secs: u64,
    pub custom: &'a [UserFilter],
}
