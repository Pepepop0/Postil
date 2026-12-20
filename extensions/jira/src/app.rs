//! The extension state machine: events in, one card out.

use postil_sdk::{Card, Event, Field, Notice, SettingsSpec, SizeClass, config_value};

use crate::app_ids::{
    BACK, LOAD_MORE, SEARCH, TEST_CONNECTION, TIMER_START, TIMER_STOP, WEEK_NEXT, WEEK_PREVIOUS,
    WEEK_THIS,
};
use crate::client::Client;
use crate::http::Http;
use crate::jql::Filter;
use crate::settings::Settings;
use crate::settings_spec;
use crate::state::{Ctx, HoursState, ListState, Tab, TimerView, View};
use crate::storage::Storage;
use crate::time::Local;
use crate::timer::{self, Timer};
use crate::view_common::{HOURS, REFRESH};
use crate::{detail_view, expanded, hours_view, list_view};

/// The manifest's `refresh_secs`: while the timer makes the host refresh every second, the
/// issues are only reloaded this often.
const RELOAD_SECS: u64 = 300;

pub struct App {
    pub(crate) client: Client,
    pub(crate) clock: Box<dyn Fn() -> u64>,
    pub(crate) settings: Settings,
    pub(crate) view: View,
    pub(crate) list: ListState,
    pub(crate) hours: HoursState,
    pub(crate) me: Option<String>,
    pub(crate) storage: Box<dyn Storage>,
    pub(crate) timer: Option<Timer>,
    /// Shown by the next card only.
    pub(crate) notice: Option<String>,
    /// The card fills the canvas: the list stays beside the open issue.
    pub(crate) expanded: bool,
    reloaded_at: u64,
}

impl App {
    pub fn new(
        http: Box<dyn Http>,
        storage: Box<dyn Storage>,
        clock: Box<dyn Fn() -> u64>,
    ) -> Self {
        Self {
            client: Client::new(http),
            clock,
            settings: Settings::from_fields(&[]),
            view: View::List,
            list: ListState::default(),
            hours: HoursState::default(),
            me: None,
            storage,
            timer: None,
            notice: None,
            expanded: false,
            reloaded_at: 0,
        }
    }

    pub fn update(&mut self, event: Event) -> Result<Card, String> {
        let outcome = match event {
            Event::SettingsChanged(fields) => self.change_settings(&fields),
            event => {
                if let Event::Init(fields) = &event {
                    self.configure(fields);
                }
                self.handle(event)
            }
        };
        if let Err(error) = outcome {
            self.fail(error);
        }
        self.render()
    }

    pub fn settings_spec(&self) -> SettingsSpec {
        settings_spec::spec(&self.settings)
    }

    fn configure(&mut self, fields: &[Field]) {
        self.settings = Settings::from_fields(fields);
        self.view = View::List;
        self.list = ListState::default();
        self.hours = HoursState::default();
        self.me = None;
        self.notice = None;
        self.timer = None;
        self.sync_timer();
    }

    /// Applies a new config in place: the open view and the shown data stay unless the new
    /// values make them invalid.
    fn change_settings(&mut self, fields: &[Field]) -> Result<(), String> {
        let mut next = Settings::from_fields(fields);
        if config_value(fields, "host.utc_offset_secs").is_none() {
            next.offset = self.settings.offset;
        }
        let relist = !self.settings.same_list_source(&next);
        let site_changed = self.settings.base_url != next.base_url;
        self.settings = next;
        self.sync_timer();
        if let Some(problem) = &self.settings.problem {
            return Err(problem.clone());
        }
        if site_changed {
            self.me = None;
            self.hours = HoursState::default();
            self.view = View::List;
        }
        if !self.list.loaded {
            return self.start();
        }
        if relist {
            return self.relist_in_place();
        }
        Ok(())
    }

    /// Reloads the first page of the current filter and search, leaving the view as it is.
    fn relist_in_place(&mut self) -> Result<(), String> {
        let filter = match self.list.filter {
            Filter::Custom(index) if index >= self.settings.filters.len() => {
                self.settings.default_filter
            }
            filter => filter,
        };
        let view = std::mem::replace(&mut self.view, View::List);
        let result = self.reload_list(filter, self.list.query.clone());
        self.view = view;
        result
    }

    /// The timer exists only while enabled; turning it off keeps the stored one for later.
    fn sync_timer(&mut self) {
        if !self.settings.timer {
            self.timer = None;
        } else if self.timer.is_none() {
            self.timer = timer::load(&*self.storage);
        }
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
            Event::Resized(size) => {
                self.expanded = matches!(size, SizeClass::Expanded);
                Ok(())
            }
            Event::SettingsAction(id) if id == TEST_CONNECTION => {
                self.settings_test_connection();
                Ok(())
            }
            Event::Action(id) => self.on_action(&id),
            Event::InputChanged(field) if field.name == SEARCH => {
                self.list.draft = field.value;
                Ok(())
            }
            Event::InputSubmitted(field) if field.name == SEARCH => self.search(field.value),
            Event::InputChanged(field) => {
                self.on_form_input(field);
                Ok(())
            }
            Event::ItemClicked(id) => self.open_detail(&id),
            Event::ItemMenu(field) => self.on_item_menu(&field),
            _ => Ok(()),
        }
    }

    fn start(&mut self) -> Result<(), String> {
        self.reloaded_at = (self.clock)();
        self.reload_list(self.settings.default_filter, String::new())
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
        let now = (self.clock)();
        let timer_tick = self.timer.is_some() && now.saturating_sub(self.reloaded_at) < RELOAD_SECS;
        if matches!(self.view, View::Hours) || timer_tick {
            return Ok(());
        }
        self.reloaded_at = now;
        self.refresh()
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
            BACK => self.go_back(),
            TEST_CONNECTION => self.test_connection(),
            TIMER_START => self.start_timer_from_detail(),
            TIMER_STOP => self.stop_timer(),
            LOAD_MORE => self.load_more(),
            HOURS => self.open_week(self.this_monday()),
            WEEK_PREVIOUS => self.shift_week(-1),
            WEEK_NEXT => self.shift_week(1),
            WEEK_THIS => self.open_week(self.this_monday()),
            _ if self.on_form_action(id)? => Ok(()),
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

    fn render(&mut self) -> Result<Card, String> {
        let notice = self.notice.take();
        let mut card = self.build_card()?;
        card.notice = notice.map(|text| Notice { text, action: None });
        card.refresh_secs = self.timer.is_some().then_some(1);
        Ok(card)
    }

    fn build_card(&self) -> Result<Card, String> {
        let ctx = self.ctx();
        match &self.view {
            View::Detail(detail) if self.expanded => {
                let origin = match detail.origin {
                    Tab::List => self.list_card(&ctx)?,
                    Tab::Hours => hours_view::card(&self.hours, &ctx),
                };
                Ok(expanded::two_columns(
                    origin,
                    detail_view::card(detail, &ctx),
                    &detail.key.to_string(),
                ))
            }
            View::Detail(detail) => Ok(detail_view::card(detail, &ctx)),
            View::List => self.list_card(&ctx),
            View::Hours => Ok(hours_view::card(&self.hours, &ctx)),
        }
    }

    fn list_card(&self, ctx: &Ctx) -> Result<Card, String> {
        match (&self.list.error, self.list.loaded) {
            (Some(error), false) => Err(error.clone()),
            _ => Ok(list_view::card(&self.list, ctx)),
        }
    }

    fn ctx(&self) -> Ctx<'_> {
        Ctx {
            timer: TimerView {
                enabled: self.settings.timer,
                running: self.timer.as_ref(),
            },
            local: self.local(),
            base: self.settings.base_url.as_deref().unwrap_or(""),
            goal_secs: self.settings.daily_goal_secs,
            custom: &self.settings.filters,
        }
    }
}
