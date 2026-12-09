//! The extension state machine: events in, one card out.

use postil_sdk::{Card, Event, Field};

use crate::app_ids::{BACK, LOAD_MORE, SEARCH, WEEK_NEXT, WEEK_PREVIOUS, WEEK_THIS};
use crate::client::Client;
use crate::http::Http;
use crate::jql::Filter;
use crate::settings::Settings;
use crate::state::{Ctx, HoursState, ListState, View};
use crate::time::Local;
use crate::view_common::{HOURS, REFRESH};
use crate::{detail_view, hours_view, list_view};

pub struct App {
    pub(crate) client: Client,
    pub(crate) clock: Box<dyn Fn() -> u64>,
    pub(crate) settings: Settings,
    pub(crate) view: View,
    pub(crate) list: ListState,
    pub(crate) hours: HoursState,
    pub(crate) me: Option<String>,
}

impl App {
    pub fn new(http: Box<dyn Http>, clock: Box<dyn Fn() -> u64>) -> Self {
        Self {
            client: Client::new(http),
            clock,
            settings: Settings::from_fields(&[]),
            view: View::List,
            list: ListState::default(),
            hours: HoursState::default(),
            me: None,
        }
    }

    pub fn update(&mut self, event: Event) -> Result<Card, String> {
        if let Event::Init(fields) = &event {
            self.configure(fields);
        }
        if let Err(error) = self.handle(event) {
            self.fail(error);
        }
        self.render()
    }

    fn configure(&mut self, fields: &[Field]) {
        self.settings = Settings::from_fields(fields);
        self.view = View::List;
        self.list = ListState::default();
        self.hours = HoursState::default();
        self.me = None;
    }

    pub(crate) fn local(&self) -> Local {
        Local {
            now: (self.clock)(),
            offset: self.settings.offset,
        }
    }

    fn handle(&mut self, event: Event) -> Result<(), String> {
        if let Some(problem) = &self.settings.problem {
            return Err(problem.clone());
        }
        match event {
            Event::Init(_) => self.start(),
            Event::Refresh => self.auto_refresh(),
            Event::Action(id) => self.on_action(&id),
            Event::InputChanged(field) if field.name == SEARCH => {
                self.list.draft = field.value;
                Ok(())
            }
            Event::InputSubmitted(field) if field.name == SEARCH => self.search(field.value),
            Event::ItemClicked(id) => self.open_detail(&id),
            _ => Ok(()),
        }
    }

    fn start(&mut self) -> Result<(), String> {
        self.reload_list(Filter::default(), String::new())
    }

    fn search(&mut self, text: String) -> Result<(), String> {
        if !matches!(self.view, View::List) {
            return Ok(());
        }
        self.list.draft.clone_from(&text);
        self.reload_list(self.list.filter, text.trim().to_owned())
    }

    /// The periodic refresh. The timesheet costs dozens of requests, so it only reloads on
    /// an explicit user action.
    fn auto_refresh(&mut self) -> Result<(), String> {
        match self.view {
            View::Hours => Ok(()),
            _ => self.refresh(),
        }
    }

    fn refresh(&mut self) -> Result<(), String> {
        match self.view {
            View::List => self.reload_list(self.list.filter, self.list.query.clone()),
            View::Detail(_) => self.refresh_detail(),
            View::Hours => self.open_week(self.hours.monday),
        }
    }

    fn on_action(&mut self, id: &str) -> Result<(), String> {
        match id {
            REFRESH => self.refresh(),
            BACK => {
                self.go_back();
                Ok(())
            }
            LOAD_MORE => self.load_more(),
            HOURS => self.open_week(self.this_monday()),
            WEEK_PREVIOUS => self.shift_week(-1),
            WEEK_NEXT => self.shift_week(1),
            WEEK_THIS => self.open_week(self.this_monday()),
            _ => match Filter::from_id(id, &self.settings.filters) {
                Some(filter) => self.reload_list(filter, self.list.query.clone()),
                None => Ok(()),
            },
        }
    }

    /// Shows the error on the view that is on screen, next to its last good content.
    fn fail(&mut self, error: String) {
        match &mut self.view {
            View::List => self.list.error = Some(error),
            View::Detail(detail) => detail.error = Some(error),
            View::Hours => self.hours.error = Some(error),
        }
    }

    fn render(&self) -> Result<Card, String> {
        let ctx = Ctx {
            local: self.local(),
            base: self.settings.base_url.as_deref().unwrap_or(""),
            goal_secs: self.settings.daily_goal_secs,
            custom: &self.settings.filters,
        };
        match &self.view {
            View::List => match (&self.list.error, self.list.loaded) {
                (Some(error), false) => Err(error.clone()),
                _ => Ok(list_view::card(&self.list, &ctx)),
            },
            View::Detail(detail) => Ok(detail_view::card(detail, &ctx)),
            View::Hours => Ok(hours_view::card(&self.hours, &ctx)),
        }
    }
}
