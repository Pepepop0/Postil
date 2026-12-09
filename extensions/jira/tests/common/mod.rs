//! A scripted `Http` fake plus a driver and card readers shared by the tests.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use jira::time::parse_timestamp;
use jira::{App, Http, Response};
use postil_sdk::{Button, Card, Component, Event, Field, Item, Metric};

pub const BASE: &str = "https://demo.example.net";

struct Route {
    needle: String,
    status: u16,
    body: String,
}

#[derive(Clone, Default)]
pub struct Fake {
    routes: Rc<RefCell<Vec<Route>>>,
    pub requests: Rc<RefCell<Vec<String>>>,
}

impl Http for Fake {
    fn get(&self, url: &str) -> Result<Response, String> {
        self.requests.borrow_mut().push(url.to_owned());
        let routes = self.routes.borrow();
        let route = routes
            .iter()
            .rev()
            .find(|route| url.contains(&route.needle));
        match route {
            Some(route) => Ok(Response {
                status: route.status,
                body: route.body.clone().into_bytes(),
            }),
            None => Err(format!("no route for {url}")),
        }
    }
}

pub fn fixture(name: &str) -> String {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{path}: {error}"))
}

pub struct Harness {
    pub app: App,
    pub fake: Fake,
    pub clock: Rc<Cell<u64>>,
}

pub fn start() -> u64 {
    parse_timestamp("2025-11-03T15:00:00Z").unwrap()
}

impl Harness {
    /// Routes for DEMO-1 and DEMO-22 under the demo base url; later routes win.
    pub fn new() -> Self {
        let fake = Fake::default();
        let clock = Rc::new(Cell::new(start()));
        let reader = clock.clone();
        let app = App::new(Box::new(fake.clone()), Box::new(move || reader.get()));
        let mut harness = Self { app, fake, clock };
        harness.file("/search/jql", "search.json");
        harness.file("/myself", "myself.json");
        harness.file("/issue/DEMO-1?", "issue.json");
        harness.file("/issue/DEMO-1/comment", "comments.json");
        harness.file("/issue/DEMO-1/worklog", "worklog_demo1.json");
        harness.file("/issue/DEMO-22/worklog", "worklog_demo22.json");
        harness
    }

    pub fn route(&mut self, needle: &str, status: u16, body: &str) {
        self.fake.routes.borrow_mut().push(Route {
            needle: needle.to_owned(),
            status,
            body: body.to_owned(),
        });
    }

    pub fn file(&mut self, needle: &str, name: &str) {
        self.route(needle, 200, &fixture(name));
    }

    pub fn init(&mut self) -> Card {
        self.init_with(&[])
    }

    pub fn init_with(&mut self, config: &[(&str, &str)]) -> Card {
        self.try_init(config).expect("init")
    }

    pub fn try_init(&mut self, config: &[(&str, &str)]) -> Result<Card, String> {
        let mut fields = vec![field("base_url", BASE)];
        fields.extend(config.iter().map(|(name, value)| field(name, value)));
        self.app.update(Event::Init(fields))
    }

    pub fn send(&mut self, event: Event) -> Card {
        self.app.update(event).expect("update")
    }

    pub fn action(&mut self, id: &str) -> Card {
        self.send(Event::Action(id.to_owned()))
    }

    pub fn input(&mut self, value: &str) -> Card {
        self.send(Event::InputChanged(field("search", value)))
    }

    pub fn submit(&mut self, value: &str) -> Card {
        self.send(Event::InputSubmitted(field("search", value)))
    }

    pub fn click(&mut self, id: &str) -> Card {
        self.send(Event::ItemClicked(id.to_owned()))
    }

    pub fn last_url(&self) -> String {
        self.fake
            .requests
            .borrow()
            .last()
            .cloned()
            .unwrap_or_default()
    }

    pub fn request_count(&self) -> usize {
        self.fake.requests.borrow().len()
    }

    pub fn urls_containing(&self, needle: &str) -> Vec<String> {
        let all = self.fake.requests.borrow();
        all.iter()
            .filter(|url| url.contains(needle))
            .cloned()
            .collect()
    }
}

pub fn field(name: &str, value: &str) -> Field {
    Field {
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

pub fn items(card: &Card, nth: usize) -> Vec<Item> {
    let lists = card.body.iter().filter_map(|component| match component {
        Component::Items(spec) => Some(spec.items.clone()),
        _ => None,
    });
    lists.into_iter().nth(nth).expect("items component")
}

pub fn ids(card: &Card) -> Vec<String> {
    items(card, 0).into_iter().map(|item| item.id).collect()
}

pub fn metric(card: &Card) -> Metric {
    card.body
        .iter()
        .find_map(|component| match component {
            Component::Metric(metric) => Some(metric.clone()),
            _ => None,
        })
        .expect("metric")
}

pub fn chips(card: &Card) -> Vec<Button> {
    card.body
        .iter()
        .find_map(|component| match component {
            Component::Buttons(buttons) => Some(buttons.clone()),
            _ => None,
        })
        .expect("chips")
}

pub fn buttons_rows(card: &Card) -> Vec<Vec<Button>> {
    let rows = card.body.iter().filter_map(|component| match component {
        Component::Buttons(buttons) => Some(buttons.clone()),
        _ => None,
    });
    rows.collect()
}

pub fn labels(buttons: &[Button]) -> Vec<String> {
    buttons.iter().map(|button| button.label.clone()).collect()
}

pub fn active(buttons: &[Button]) -> Vec<String> {
    let on = buttons.iter().filter(|button| button.active);
    on.map(|button| button.label.clone()).collect()
}

pub fn card_button_ids(card: &Card) -> Vec<String> {
    card.buttons
        .iter()
        .map(|button| button.id.clone())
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

pub fn headings(card: &Card) -> Vec<String> {
    card.body
        .iter()
        .filter_map(|component| match component {
            Component::Heading(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub fn markdown(card: &Card) -> String {
    card.body
        .iter()
        .find_map(|component| match component {
            Component::Markdown(doc) => Some(doc.source.clone()),
            _ => None,
        })
        .expect("markdown")
}

pub fn last_text(card: &Card) -> Option<String> {
    match card.body.last() {
        Some(Component::Text(text)) => Some(text.clone()),
        _ => None,
    }
}
