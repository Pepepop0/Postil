//! Shared harness for the card UI tests: a hub with one card whose events a recorder keeps.

// Every test binary uses a different subset of this harness.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Entity, Modifiers, MouseButton, Point, TestAppContext, VisualTestContext, point, px};
use postil_app::app::{CardState, Hub};
use postil_app::paths::Paths;
use postil_app::render::CommandSink;
use postil_host::{Button, Card, Command, Component, Event, Item, Update};

#[derive(Default)]
pub struct Recorder(RefCell<Vec<Event>>);

impl CommandSink for Recorder {
    fn send(&self, command: Command) {
        if let Command::Event(event) = command {
            self.0.borrow_mut().push(event);
        }
    }
}

impl Recorder {
    pub fn take(&self) -> Vec<Event> {
        std::mem::take(&mut self.0.borrow_mut())
    }

    /// The names of the `Action` events recorded so far (and forgets all events).
    pub fn actions(&self) -> Vec<String> {
        let events = self.take();
        let names = events.into_iter().filter_map(|event| match event {
            Event::Action(name) => Some(name),
            _ => None,
        });
        names.collect()
    }
}

pub struct Harness {
    pub hub: Entity<Hub>,
    pub recorder: Rc<Recorder>,
    /// What the card sent while it started (the size class), before the test began.
    pub started: Vec<Event>,
    _home: tempfile::TempDir,
}

pub fn item(id: &str) -> Item {
    Item {
        id: id.to_string(),
        title: format!("Title {id}"),
        subtitle: Some("subtitle".to_string()),
        meta: None,
        badge: None,
        url: None,
        color: Some("azul".to_string()),
        pinned: false,
        selected: false,
        menu: Vec::new(),
        checkbox: None,
    }
}

pub fn button(id: &str) -> Button {
    Button {
        id: id.to_string(),
        label: format!("Label {id}"),
        active: false,
        color: None,
        drop_target: false,
    }
}

pub fn card(body: Vec<Component>) -> Card {
    Card {
        title: "Card".to_string(),
        body,
        buttons: Vec::new(),
        shortcuts: Vec::new(),
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}

pub fn update(card: Card) -> Update {
    Update {
        extension: "c".to_string(),
        result: Ok(card),
    }
}

pub fn open(cx: &mut TestAppContext, first: Card) -> (Harness, &mut VisualTestContext) {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::under_home(home.path());
    let (hub, cx) = cx.add_window_view(|window, cx| Hub::open(paths, window, cx));
    let recorder = Rc::new(Recorder::default());
    let sink = recorder.clone();
    hub.update_in(cx, |hub, window, cx| {
        hub.add_card(CardState::with_sink("c", "Card", sink), cx);
        hub.apply(update(first), window, cx);
    });
    cx.run_until_parked();
    activate(cx);
    let started = recorder.take();
    (
        Harness {
            hub,
            recorder,
            started,
            _home: home,
        },
        cx,
    )
}

pub fn activate(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

pub fn apply(h: &Harness, cx: &mut VisualTestContext, card: Card) {
    h.hub
        .update_in(cx, |hub, window, cx| hub.apply(update(card), window, cx));
    cx.run_until_parked();
}

/// Clicks down the card until `matches` accepts the events a click produced; returns that point.
pub fn find_by_click(
    h: &Harness,
    cx: &mut VisualTestContext,
    matches: impl Fn(&[Event]) -> bool,
) -> Point<gpui::Pixels> {
    for y in (20..700).step_by(3) {
        let at = point(px(120.0), px(y as f32));
        cx.simulate_click(at, Modifiers::none());
        if matches(&h.recorder.take()) {
            return at;
        }
    }
    panic!("no row produced the wanted event");
}

pub fn clicked(id: &'static str) -> impl Fn(&[Event]) -> bool {
    move |events| {
        events
            .iter()
            .any(|e| matches!(e, Event::ItemClicked(i) if i == id))
    }
}

pub fn drag(cx: &mut VisualTestContext, from: Point<gpui::Pixels>, to: Point<gpui::Pixels>) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    let steps = 6;
    for step in 1..=steps {
        let t = step as f32 / steps as f32;
        let at = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::none());
    }
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
}
