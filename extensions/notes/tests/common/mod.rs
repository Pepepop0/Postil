//! In-memory `Files` with the host's semantics, plus a driver and card readers for the tests.
#![allow(dead_code)]

use std::cell::Cell;
use std::rc::Rc;

use notes::App;
use postil_sdk::{
    Button, Card, Component, Drop as DropEvent, DropPosition, Event, Field, InputSpec, Item,
    MarkdownDoc,
};

mod fake;

#[allow(unused_imports)]
pub use fake::{FakeFiles, META};

pub const START: u64 = 1_760_000_000;

pub struct Harness {
    pub app: App,
    pub files: FakeFiles,
    pub clock: Rc<Cell<u64>>,
}

impl Harness {
    pub fn new() -> Self {
        let clock = Rc::new(Cell::new(START));
        let files = FakeFiles::new(clock.clone());
        let reader = clock.clone();
        let app = App::new(Box::new(files.clone()), Box::new(move || reader.get()));
        Self { app, files, clock }
    }

    pub fn tick(&self, secs: u64) {
        self.clock.set(self.clock.get() + secs);
    }

    pub fn init(&mut self) -> Card {
        self.init_with(&[])
    }

    pub fn init_with(&mut self, config: &[(&str, &str)]) -> Card {
        let fields = config.iter().map(|(name, value)| field(name, value));
        self.send(Event::Init(fields.collect()))
    }

    pub fn send(&mut self, event: Event) -> Card {
        self.app.update(event).expect("update")
    }

    pub fn action(&mut self, id: &str) -> Card {
        self.send(Event::Action(id.to_owned()))
    }

    pub fn input(&mut self, name: &str, value: &str) -> Card {
        self.send(Event::InputChanged(field(name, value)))
    }

    pub fn submit(&mut self, name: &str, value: &str) -> Card {
        self.send(Event::InputSubmitted(field(name, value)))
    }

    pub fn click(&mut self, id: &str) -> Card {
        self.send(Event::ItemClicked(id.to_owned()))
    }

    pub fn menu(&mut self, file: &str, entry: &str) -> Card {
        self.send(Event::ItemMenu(field(file, entry)))
    }

    pub fn edit(&mut self, text: &str) -> Card {
        self.send(Event::TextChanged(text.to_owned()))
    }

    pub fn drop(&mut self, item: &str, target: &str, position: DropPosition) -> Card {
        self.send(Event::Dropped(DropEvent {
            item: item.to_owned(),
            target: target.to_owned(),
            position,
        }))
    }

    /// Creates a titled note with `body` from the list view and returns to the list.
    pub fn make_note(&mut self, title: &str, body: &str) -> String {
        self.action("new");
        let card = self.submit("title", title);
        let file = format!("{title}.md");
        assert_eq!(
            input(&card, "title").map(|i| i.value),
            Some(title.to_owned())
        );
        self.edit(body);
        self.action("back");
        file
    }
}

pub fn field(name: &str, value: &str) -> Field {
    Field {
        name: name.to_owned(),
        value: value.to_owned(),
    }
}

/// Every row of every `Items` component, in order.
pub fn items(card: &Card) -> Vec<Item> {
    let mut out = Vec::new();
    for component in &card.body {
        if let Component::Items(spec) = component {
            out.extend(spec.items.clone());
        }
    }
    out
}

pub fn ids(card: &Card) -> Vec<String> {
    items(card).into_iter().map(|item| item.id).collect()
}

pub fn reorderable(card: &Card) -> bool {
    card.body
        .iter()
        .any(|c| matches!(c, Component::Items(spec) if spec.reorderable))
}

pub fn headings(card: &Card) -> Vec<String> {
    let headings = card.body.iter().filter_map(|c| match c {
        Component::Heading(text) => Some(text.clone()),
        _ => None,
    });
    headings.collect()
}

pub fn texts(card: &Card) -> Vec<String> {
    let texts = card.body.iter().filter_map(|c| match c {
        Component::Text(text) => Some(text.clone()),
        _ => None,
    });
    texts.collect()
}

/// The error and notice lines (the stats line under the editor is not one).
pub fn messages(card: &Card) -> Vec<String> {
    let all = texts(card).into_iter();
    all.filter(|t| t.starts_with("Erro:") || t.starts_with("Aviso:"))
        .collect()
}

/// The buttons of the first `Buttons` component (the folder chips in the list view).
pub fn chips(card: &Card) -> Vec<Button> {
    card.body
        .iter()
        .find_map(|c| match c {
            Component::Buttons(buttons) => Some(buttons.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

pub fn chip_labels(card: &Card) -> Vec<String> {
    chips(card).into_iter().map(|b| b.label).collect()
}

pub fn markdown(card: &Card) -> MarkdownDoc {
    card.body
        .iter()
        .find_map(|c| match c {
            Component::Markdown(doc) => Some(doc.clone()),
            _ => None,
        })
        .expect("markdown component")
}

pub fn input(card: &Card, id: &str) -> Option<InputSpec> {
    card.body.iter().find_map(|c| match c {
        Component::Input(spec) if spec.id == id => Some(spec.clone()),
        _ => None,
    })
}

pub fn card_button(card: &Card, id: &str) -> Button {
    let found = card.buttons.iter().find(|button| button.id == id);
    found
        .cloned()
        .unwrap_or_else(|| panic!("no card button {id}"))
}

pub fn item(card: &Card, id: &str) -> Item {
    let found = items(card).into_iter().find(|item| item.id == id);
    found.unwrap_or_else(|| panic!("no item {id}"))
}
