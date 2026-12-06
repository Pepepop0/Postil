use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{Modifiers, MouseButton, TestAppContext, VisualContext, point, px};
use postil_app::app::{CardState, Hub};
use postil_app::grid::{Layout, Rect, load_layout};
use postil_app::paths::Paths;
use postil_app::render::{CommandSink, DEBOUNCE};
use postil_host::{Card, Command, Component, Event, MarkdownDoc, Update};

/// Two extension folders without a manifest: each becomes an error card, no WASM needed.
fn home_with_two_broken_extensions() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    for id in ["alpha", "beta"] {
        std::fs::create_dir_all(home.path().join("extensions").join(id)).unwrap();
    }
    home
}

#[gpui::test]
fn dragging_a_title_bar_moves_the_card_snaps_rejects_collisions_and_saves(cx: &mut TestAppContext) {
    let home = home_with_two_broken_extensions();
    let paths = Paths::under_home(home.path());
    let layout_file = paths.layout_file();
    let (hub, cx) = cx.add_window_view(|window, cx| Hub::open(paths, window, cx));
    let metrics = hub.read_with(cx, |hub, _| hub.metrics);
    assert!(metrics.col_width > 1.0, "the hub must have been drawn once");
    let pitch_x = metrics.col_width + metrics.gap;
    let pitch_y = metrics.row_height + metrics.gap;

    // Grab "alpha" (cells 0..4) by its title bar, inside the grid padding.
    let grab = point(px(12.0 + 20.0), px(12.0 + 10.0));
    let drag = |cx: &mut gpui::VisualTestContext, dx: f32, dy: f32| {
        cx.simulate_mouse_down(grab, MouseButton::Left, Modifiers::none());
        let target = point(grab.x + px(dx), grab.y + px(dy));
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    };

    // A plain click on the title bar changes nothing and must not touch the disk.
    drag(cx, 0.0, 0.0);
    assert!(!layout_file.exists());

    // Four columns right would land on "beta": rejected, nothing saved.
    drag(cx, pitch_x * 4.0 + 5.0, 0.0);
    assert_eq!(
        hub.read_with(cx, |h, _| h.grid.rect("alpha")),
        Some(Rect {
            x: 0,
            y: 0,
            w: 4,
            h: 3
        })
    );
    assert!(!layout_file.exists());

    // 3.2 rows down snaps to 3 and is free: moved and written to layout.toml.
    drag(cx, 0.0, pitch_y * 3.2);
    let moved = Rect {
        x: 0,
        y: 3,
        w: 4,
        h: 3,
    };
    assert_eq!(hub.read_with(cx, |h, _| h.grid.rect("alpha")), Some(moved));
    let saved: Layout = load_layout(&layout_file).unwrap().layout;
    let alpha = saved.card.iter().find(|p| p.id == "alpha").unwrap();
    assert_eq!(alpha.rect(), moved);
}

#[derive(Default)]
struct Recorder(RefCell<Vec<Event>>);

impl CommandSink for Recorder {
    fn send(&self, command: Command) {
        if let Command::Event(event) = command {
            self.0.borrow_mut().push(event);
        }
    }
}

fn document_card(editable: bool) -> Update {
    Update {
        extension: "doc".to_string(),
        result: Ok(Card {
            title: "Doc".to_string(),
            body: vec![Component::Markdown(MarkdownDoc {
                source: String::new(),
                editable,
            })],
            buttons: Vec::new(),
        }),
    }
}

#[gpui::test]
fn switching_the_editor_off_sends_the_edit_that_was_still_pending(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().unwrap();
    let (hub, cx) =
        cx.add_window_view(|window, cx| Hub::open(Paths::under_home(home.path()), window, cx));
    let recorder = Rc::new(Recorder::default());
    hub.update_in(cx, |hub, window, cx| {
        hub.add_card(CardState::with_sink("doc", "Doc", recorder.clone()));
        hub.apply(document_card(true), window, cx);
    });
    cx.run_until_parked();
    let editor = hub.read_with(cx, |hub, _| hub.cards[0].widgets.documents[&0].clone());
    cx.focus(&editor);
    cx.simulate_keystrokes("h i");
    assert!(
        recorder.0.borrow().is_empty(),
        "the debounce has not fired yet"
    );
    // Only the hub may keep the editor alive, as in the app.
    drop(editor);

    // The extension answers a toggle with a card that has no editor anymore.
    hub.update_in(cx, |hub, window, cx| {
        hub.apply(document_card(false), window, cx)
    });
    cx.executor()
        .advance_clock(DEBOUNCE * 2 + Duration::from_millis(1));
    cx.run_until_parked();

    assert_eq!(*recorder.0.borrow(), [Event::TextChanged("hi".to_string())]);
    assert!(hub.read_with(cx, |hub, _| hub.cards[0].widgets.documents.is_empty()));
}
