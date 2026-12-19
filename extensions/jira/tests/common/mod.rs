//! A scripted `Http` fake plus a driver and card readers shared by the tests.
#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use jira::time::parse_timestamp;
use jira::{App, Http, Response, Storage};
use postil_sdk::{Button, Card, Component, Event, Field, Item, Metric};

pub const BASE: &str = "https://demo.example.net";

struct Route {
    needle: String,
    status: u16,
    body: String,
}

/// A queued POST answer: `(status, body)`, or a transport error.
type PostReply = Result<(u16, String), String>;

pub struct Post {
    pub url: String,
    pub body: serde_json::Value,
}

#[derive(Clone, Default)]
pub struct Fake {
    routes: Rc<RefCell<Vec<Route>>>,
    pub requests: Rc<RefCell<Vec<String>>>,
    pub posts: Rc<RefCell<Vec<Post>>>,
    replies: Rc<RefCell<VecDeque<PostReply>>>,
}

/// An in-memory `Storage` that outlives the `App`, to test restarts.
#[derive(Clone, Default)]
pub struct MemStorage {
    pub files: Rc<RefCell<HashMap<String, Vec<u8>>>>,
}

impl Storage for MemStorage {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.files.borrow().get(name).cloned())
    }

    fn write(&self, name: &str, data: &[u8]) -> Result<(), String> {
        self.files
            .borrow_mut()
            .insert(name.to_owned(), data.to_vec());
        Ok(())
    }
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

    /// Answers with the next queued reply, else `201 {}`.
    fn post(&self, url: &str, body: &[u8]) -> Result<Response, String> {
        let body = serde_json::from_slice(body).map_err(|error| error.to_string())?;
        self.posts.borrow_mut().push(Post {
            url: url.to_owned(),
            body,
        });
        let reply = self.replies.borrow_mut().pop_front();
        let (status, body) = reply.unwrap_or_else(|| Ok((201, "{}".to_owned())))?;
        Ok(Response {
            status,
            body: body.into_bytes(),
        })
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
    pub storage: MemStorage,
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
        let storage = MemStorage::default();
        let app = App::new(
            Box::new(fake.clone()),
            Box::new(storage.clone()),
            Box::new(move || reader.get()),
        );
        let mut harness = Self {
            app,
            fake,
            clock,
            storage,
        };
        harness.file("/search/jql", "search.json");
        harness.file("/myself", "myself.json");
        harness.file("/issue/DEMO-1?", "issue.json");
        harness.file("/issue/DEMO-1/comment", "comments.json");
        harness.file("/issue/DEMO-1/worklog", "worklog_demo1.json");
        harness.file("/issue/DEMO-22/worklog", "worklog_demo22.json");
        harness
    }

    /// Queues the answer of the next POST.
    pub fn reply_post(&mut self, status: u16, body: &str) {
        self.fake
            .replies
            .borrow_mut()
            .push_back(Ok((status, body.to_owned())));
    }

    /// Queues a transport failure (timeout, broken read) for the next POST.
    pub fn fail_post(&mut self, message: &str) {
        self.fake
            .replies
            .borrow_mut()
            .push_back(Err(message.to_owned()));
    }

    /// A new `App` over the same fake network, storage and clock, as after a restart.
    pub fn restart(&mut self) {
        let reader = self.clock.clone();
        self.app = App::new(
            Box::new(self.fake.clone()),
            Box::new(self.storage.clone()),
            Box::new(move || reader.get()),
        );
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
        self.try_init_at(BASE, config)
    }

    pub fn try_init_at(&mut self, base: &str, config: &[(&str, &str)]) -> Result<Card, String> {
        let mut fields = vec![field("base_url", base)];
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

    pub fn menu(&mut self, item: &str, entry: &str) -> Card {
        self.send(Event::ItemMenu(field(item, entry)))
    }

    pub fn type_in(&mut self, id: &str, value: &str) -> Card {
        self.send(Event::InputChanged(field(id, value)))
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

pub fn notice(card: &Card) -> Option<String> {
    card.notice.as_ref().map(|notice| notice.text.clone())
}

/// The value the host is told to show in the input `id`.
pub fn input_value(card: &Card, id: &str) -> Option<String> {
    card.body.iter().find_map(|component| match component {
        Component::Input(spec) if spec.id == id => Some(spec.value.clone()),
        _ => None,
    })
}

/// Every button of the body, in order.
pub fn body_buttons(card: &Card) -> Vec<Button> {
    buttons_rows(card).into_iter().flatten().collect()
}

pub fn button_by_id(card: &Card, id: &str) -> Option<Button> {
    body_buttons(card)
        .into_iter()
        .find(|button| button.id == id)
}

/// The local day number of `start()`, a Monday.
pub fn monday() -> i64 {
    i64::try_from(start() / 86_400).unwrap()
}

pub fn day_id(offset: i64) -> String {
    format!("wl-day-{}", monday() + offset)
}
