//! A native harness: the real `App` over fake ports and a settable clock.
#![allow(dead_code)]

use std::cell::Cell;
use std::rc::Rc;

use postil_sdk::{Button, Card, Component, Event, Field, Item};
use tasks::date::{Date, Hm, Local};
use tasks::task::Task;
use tasks::{App, Ports};

mod fake;
pub use fake::{FakeNotifier, FakeStorage};

/// UTC-3, to catch code that forgets the offset.
pub const OFFSET: i32 = -10_800;

/// Unix seconds of a local day and time.
pub fn at(date: &str, time: &str) -> u64 {
    let date = Date::try_from(date.to_owned()).expect("date");
    let time = Hm::try_from(time.to_owned()).expect("time");
    let secs = Local {
        now: 0,
        offset: OFFSET,
    }
    .instant(date, time);
    u64::try_from(secs).expect("after 1970")
}

pub fn field(name: &str, value: &str) -> Field {
    Field {
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

pub struct Harness {
    pub app: App,
    pub clock: Rc<Cell<u64>>,
    pub storage: FakeStorage,
    pub notifier: FakeNotifier,
}

impl Harness {
    /// Starts on Monday 2026-11-30 at 10:00 with the default config.
    pub fn new() -> Self {
        Self::with_config(&[])
    }

    pub fn with_config(config: &[(&str, &str)]) -> Self {
        Self::over(FakeStorage::default(), config)
    }

    /// Starts over an existing storage, as a restart of the app would.
    pub fn over(storage: FakeStorage, config: &[(&str, &str)]) -> Self {
        Self::over_at(storage, ("2026-11-30", "10:00"), config)
    }

    pub fn over_at(storage: FakeStorage, start: (&str, &str), config: &[(&str, &str)]) -> Self {
        let clock = Rc::new(Cell::new(at(start.0, start.1)));
        let notifier = FakeNotifier::default();
        let ticks = clock.clone();
        let ports = Ports {
            storage: Box::new(storage.clone()),
            notifier: Box::new(notifier.clone()),
            clock: Box::new(move || ticks.get()),
        };
        let mut harness = Self {
            app: App::new(ports),
            clock,
            storage,
            notifier,
        };
        harness.init(config);
        harness
    }

    pub fn init(&mut self, config: &[(&str, &str)]) -> Card {
        let mut fields = vec![field("host.utc_offset_secs", &OFFSET.to_string())];
        fields.extend(config.iter().map(|(name, value)| field(name, value)));
        self.send(Event::Init(fields))
    }

    pub fn set_now(&self, date: &str, time: &str) {
        self.clock.set(at(date, time));
    }

    pub fn send(&mut self, event: Event) -> Card {
        self.app.update(event).expect("update")
    }

    pub fn refresh(&mut self) -> Card {
        self.send(Event::Refresh)
    }

    pub fn action(&mut self, id: &str) -> Card {
        self.send(Event::Action(id.to_owned()))
    }

    pub fn type_in(&mut self, input: &str, text: &str) -> Card {
        self.send(Event::InputChanged(field(input, text)))
    }

    pub fn submit(&mut self, input: &str, text: &str) -> Card {
        self.send(Event::InputSubmitted(field(input, text)))
    }

    /// Quick add in the capture input.
    pub fn add(&mut self, text: &str) -> Card {
        self.submit("capture", text)
    }

    pub fn switch_to(&mut self, view: &str) -> Card {
        self.action(&format!("view:{view}"))
    }

    /// The tasks as stored in `tasks.json`.
    pub fn tasks(&self) -> Vec<Task> {
        let file = self.storage.json("tasks.json");
        serde_json::from_value(file["tasks"].clone()).expect("tasks")
    }

    pub fn task(&self, title: &str) -> Task {
        let found = self.tasks().into_iter().find(|task| task.title == title);
        found.unwrap_or_else(|| panic!("no task '{title}'"))
    }
}

pub fn items(card: &Card) -> Vec<Item> {
    card.body
        .iter()
        .filter_map(|component| match component {
            Component::Items(spec) => Some(spec.items.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

pub fn titles(card: &Card) -> Vec<String> {
    items(card).into_iter().map(|item| item.title).collect()
}

pub fn headings(card: &Card) -> Vec<String> {
    card.body
        .iter()
        .filter_map(|component| match component {
            Component::Heading(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub fn texts(card: &Card) -> Vec<String> {
    card.body
        .iter()
        .filter_map(|component| match component {
            Component::Text(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub fn buttons(card: &Card) -> Vec<Button> {
    card.body
        .iter()
        .filter_map(|component| match component {
            Component::Buttons(buttons) => Some(buttons.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

pub fn item_by_title(card: &Card, title: &str) -> Item {
    let found = items(card).into_iter().find(|item| item.title == title);
    found.unwrap_or_else(|| panic!("no row '{title}'"))
}
