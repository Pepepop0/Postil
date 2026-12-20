use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};
use postil_app::app::{CardState, Hub};
use postil_app::paths::Paths;
use postil_app::theme::{Density, RowLines};
use postil_host::{Card, ColorStyle, Command, Component, Event, Item, ItemsSpec, Update};
use std::cell::RefCell;
use std::rc::Rc;

#[test]
fn density_has_the_mockup_row_heights() {
    assert_eq!(Density::Comfortable.row_height(RowLines::One), 36.0);
    assert_eq!(Density::Comfortable.row_height(RowLines::Two), 44.0);
    assert_eq!(Density::Compact.row_height(RowLines::One), 32.0);
    assert_eq!(Density::Compact.row_height(RowLines::Two), 40.0);
    assert_eq!(Density::default(), Density::Comfortable);
}

#[derive(Default)]
struct Clicks(RefCell<Vec<Event>>);

impl postil_app::render::CommandSink for Clicks {
    fn send(&self, command: Command) {
        if let Command::Event(event) = command {
            self.0.borrow_mut().push(event);
        }
    }
}

fn item(id: &str, subtitle: Option<&str>) -> Item {
    Item {
        id: id.to_string(),
        title: format!("Title {id}"),
        subtitle: subtitle.map(str::to_string),
        meta: None,
        badge: None,
        url: None,
        color: None,
        pinned: false,
        selected: false,
        menu: Vec::new(),
        checkbox: None,
    }
}

fn card() -> Card {
    Card {
        title: "Card".to_string(),
        body: vec![Component::Items(ItemsSpec {
            items: vec![item("one", None), item("two", Some("subtitle"))],
            reorderable: false,
            color_style: ColorStyle::Bar,
        })],
        buttons: Vec::new(),
        shortcuts: Vec::new(),
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}

/// How many 1 px steps down the card respond to a click on the item.
fn height_of(clicks: &Clicks, cx: &mut VisualTestContext, id: &str) -> usize {
    let hit = |clicks: &Clicks, cx: &mut VisualTestContext, y: usize| {
        cx.simulate_click(point(px(120.0), px(y as f32)), Modifiers::none());
        let events = std::mem::take(&mut *clicks.0.borrow_mut());
        events
            .iter()
            .any(|event| matches!(event, Event::ItemClicked(clicked) if clicked == id))
    };
    let first = (60..400)
        .find(|y| hit(clicks, cx, *y))
        .expect("the row is clickable");
    (first..first + 80).filter(|y| hit(clicks, cx, *y)).count()
}

#[gpui::test]
fn switches_row_heights(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::under_home(home.path());
    let (hub, cx) = cx.add_window_view(|window, cx| Hub::open(paths, window, cx));
    let clicks = Rc::new(Clicks::default());
    hub.update_in(cx, |hub, window, cx| {
        hub.add_card(CardState::with_sink("c", "Card", clicks.clone()), cx);
        let update = Update {
            extension: "c".to_string(),
            result: Ok(card()),
        };
        hub.apply(update, window, cx);
    });
    cx.run_until_parked();
    cx.update(|window, _| window.activate_window());

    let measured =
        |cx: &mut VisualTestContext| (height_of(&clicks, cx, "one"), height_of(&clicks, cx, "two"));
    assert_eq!(measured(cx), (36, 44), "comfortable");

    hub.update(cx, |hub, cx| hub.set_density(Density::Compact, cx));
    cx.run_until_parked();
    assert_eq!(measured(cx), (32, 40), "compact");

    hub.update(cx, |hub, cx| hub.set_density(Density::Comfortable, cx));
    cx.run_until_parked();
    assert_eq!(measured(cx), (36, 44), "back to comfortable");
}
