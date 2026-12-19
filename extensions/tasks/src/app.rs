//! The extension state machine: events in, one card out.

mod detail;
mod list;
mod ops;

use postil_sdk::{Card, Event, Field, Notice};

use crate::card;
use crate::date::Local;
use crate::ports::Ports;
use crate::reminders::{Reminders, Rules};
use crate::settings::Settings;
use crate::store::Store;
use crate::task::Task;
use crate::views::View;

/// What the detail card shows besides the task: the texts the user is typing.
#[derive(Debug)]
pub struct Detail {
    pub id: String,
    pub title: String,
    pub date: String,
    pub time: String,
    pub reminders: String,
    pub editing: bool,
}

#[derive(Debug)]
pub enum Screen {
    List,
    Detail(Detail),
}

#[derive(Debug)]
pub struct Ui {
    pub view: View,
    pub selected: Option<String>,
    /// The quick-add text.
    pub capture: String,
    /// Set for the one card that must focus the capture input.
    pub focus_capture: bool,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            view: View::Today,
            selected: None,
            capture: String::new(),
            focus_capture: true,
        }
    }
}

/// The last change that can be undone: the task as it was and where it sat in the list.
#[derive(Debug)]
pub struct Undo {
    pub task: Task,
    pub index: usize,
}

pub struct App {
    pub(crate) ports: Ports,
    pub(crate) settings: Settings,
    pub(crate) local: Local,
    pub(crate) store: Store,
    pub(crate) reminders: Reminders,
    pub(crate) screen: Screen,
    pub(crate) ui: Ui,
    undo: Option<Undo>,
    notice: Option<Notice>,
    pub(crate) warnings: Vec<String>,
    pub(crate) error: Option<String>,
    loaded: bool,
}

impl App {
    pub fn new(ports: Ports) -> Self {
        Self {
            ports,
            settings: Settings::default(),
            local: Local { now: 0, offset: 0 },
            store: Store::default(),
            reminders: Reminders::default(),
            screen: Screen::List,
            ui: Ui::default(),
            undo: None,
            notice: None,
            warnings: Vec::new(),
            error: None,
            loaded: false,
        }
    }

    pub fn update(&mut self, event: Event) -> Result<Card, String> {
        if let Event::Init(fields) = &event {
            self.configure(fields);
        }
        self.local = Local {
            now: (self.ports.clock)(),
            offset: self.settings.offset,
        };
        if !matches!(event, Event::Refresh) {
            self.error = None;
        }
        if !self.loaded {
            self.load()?;
        }
        if let Err(error) = self.handle(event) {
            self.error = Some(error);
        }
        let mut card = card::build(self);
        card.notice = self.notice.take();
        self.ui.focus_capture = false;
        Ok(card)
    }

    fn configure(&mut self, fields: &[Field]) {
        self.settings = Settings::from_fields(fields);
        self.screen = Screen::List;
        self.ui = Ui::default();
        self.undo = None;
        self.loaded = false;
    }

    fn load(&mut self) -> Result<(), String> {
        let storage = &*self.ports.storage;
        let (store, warning) = Store::load(storage)?;
        let (reminders, reminders_warning) = Reminders::load(storage)?;
        self.store = store;
        self.reminders = reminders;
        self.warnings = warning.into_iter().chain(reminders_warning).collect();
        self.loaded = true;
        Ok(())
    }

    fn handle(&mut self, event: Event) -> Result<(), String> {
        match event {
            Event::Init(_) | Event::Refresh => self.check_reminders(),
            Event::Action(id) => self.on_action(&id),
            Event::TextChanged(text) => self.on_description(&text),
            Event::InputChanged(field) => self.on_input_changed(&field.name, field.value),
            Event::InputSubmitted(field) => self.on_input_submitted(&field.name, &field.value),
            Event::ItemClicked(id) => self.open(&id),
            Event::ItemToggled(id) => self.toggle(&id),
            Event::ItemMenu(field) => self.apply(&field.name, &field.value),
            Event::Submitted(_) | Event::Dropped(_) | Event::AssetPasted(_) => Ok(()),
        }
    }

    fn check_reminders(&mut self) -> Result<(), String> {
        let rules = Rules {
            local: self.local,
            lead_minutes: self.settings.reminder_lead_minutes,
            morning_summary: self.settings.morning_summary,
        };
        let tasks = &self.store.tasks;
        if self.reminders.check(tasks, rules, &*self.ports.notifier) {
            self.reminders.save(&*self.ports.storage)?;
        }
        Ok(())
    }

    fn on_action(&mut self, id: &str) -> Result<(), String> {
        if id == crate::ids::UNDO {
            return self.undo();
        }
        match self.screen {
            Screen::List => self.list_action(id),
            Screen::Detail(_) => self.detail_action(id),
        }
    }

    fn on_input_changed(&mut self, name: &str, value: String) -> Result<(), String> {
        match self.screen {
            Screen::List => self.list_input_changed(name, value),
            Screen::Detail(_) => self.detail_input_changed(name, value),
        }
    }

    fn on_input_submitted(&mut self, name: &str, value: &str) -> Result<(), String> {
        match self.screen {
            Screen::List => self.list_input_submitted(name, value),
            Screen::Detail(_) => self.detail_input_submitted(name, value),
        }
    }

    /// Saves the list; on failure the change stays in memory and the error is shown.
    pub(crate) fn persist(&self) -> Result<(), String> {
        self.store.save(&*self.ports.storage)
    }
}
