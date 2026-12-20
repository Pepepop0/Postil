use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualContext, point, px};
use postil_app::app::{CardState, Hub};
use postil_app::grid::{DEFAULT_H, DEFAULT_W, Layout, Rect, load_layout};
use postil_app::paths::Paths;
use postil_app::render::{CommandSink, DEBOUNCE};
use postil_app::theme;
use postil_host::{Card, Command, Component, Event, MarkdownDoc, SizeClass, Update};

/// Two active extension folders without a manifest: each becomes an error card, no WASM needed.
fn home_with_two_broken_extensions() -> tempfile::TempDir {
    let home = tempfile::tempdir().unwrap();
    for id in ["alpha", "beta"] {
        std::fs::create_dir_all(home.path().join("extensions").join(id)).unwrap();
    }
    let config = home.path().join("config");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("extensions.toml"),
        "active = [\"alpha\", \"beta\"]\n",
    )
    .unwrap();
    home
}

#[gpui::test]
fn dragging_a_title_bar_moves_the_card_snaps_rejects_collisions_and_saves(cx: &mut TestAppContext) {
    let home = home_with_two_broken_extensions();
    let paths = Paths::under_home(home.path());
    let layout_file = paths.layout_file();
    let (hub, cx) = cx.add_window_view(|window, cx| Hub::open(paths, window, cx));
    hub.update(cx, |hub, cx| hub.set_organize_mode(true, cx));
    cx.run_until_parked();
    let metrics = hub.read_with(cx, |hub, _| hub.metrics);
    assert!(metrics.col_width > 1.0, "the hub must have been drawn once");
    let pitch_x = metrics.col_width + metrics.gap;
    let pitch_y = metrics.row_height + metrics.gap;

    // Grab "alpha" (the first cell) by its title bar, inside the grid padding.
    let grab = point(px(theme::GRID_PADDING + 20.0), px(theme::CANVAS_TOP + 10.0));
    let drag = |cx: &mut gpui::VisualTestContext, dx: f32, dy: f32| {
        cx.simulate_mouse_down(grab, MouseButton::Left, Modifiers::none());
        let target = point(grab.x + px(dx), grab.y + px(dy));
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    };

    // A plain click on the title bar changes nothing and must not touch the disk.
    drag(cx, 0.0, 0.0);
    assert!(!layout_file.exists());

    // One column right would still overlap "beta", next to it: rejected, nothing saved.
    drag(cx, pitch_x + 5.0, 0.0);
    let start = Rect {
        x: 0,
        y: 0,
        w: DEFAULT_W,
        h: DEFAULT_H,
    };
    assert_eq!(hub.read_with(cx, |h, _| h.grid.rect("alpha")), Some(start));
    assert!(!layout_file.exists());

    // Just over a card height down snaps below "beta" and is free: moved and written to layout.toml.
    drag(cx, 0.0, pitch_y * (DEFAULT_H as f32 + 0.2));
    let moved = Rect {
        y: DEFAULT_H,
        ..start
    };
    assert_eq!(hub.read_with(cx, |h, _| h.grid.rect("alpha")), Some(moved));
    let saved: Layout = load_layout(&layout_file).unwrap().layout;
    let alpha = saved.card.iter().find(|p| p.id == "alpha").unwrap();
    assert_eq!(alpha.rect(), moved);
}

#[gpui::test]
fn resizing_snaps_live_shows_the_hint_and_saves_on_release(cx: &mut TestAppContext) {
    let home = home_with_two_broken_extensions();
    let paths = Paths::under_home(home.path());
    let layout_file = paths.layout_file();
    let (hub, cx) = cx.add_window_view(|window, cx| Hub::open(paths, window, cx));
    hub.update(cx, |hub, cx| hub.set_organize_mode(true, cx));
    cx.run_until_parked();
    let metrics = hub.read_with(cx, |hub, _| hub.metrics);
    let pitch_x = metrics.col_width + metrics.gap;
    let pitch_y = metrics.row_height + metrics.gap;
    let start = Rect {
        x: 0,
        y: 0,
        w: DEFAULT_W,
        h: DEFAULT_H,
    };
    let rect = |hub: &Entity<Hub>, cx: &mut gpui::VisualTestContext| {
        hub.read_with(cx, |h, _| h.display_rect("alpha"))
    };

    // The handle sits in the bottom-right corner of "alpha", inside the grid padding.
    let bounds = metrics.bounds(&start);
    let handle = point(
        px(theme::GRID_PADDING + bounds.left + bounds.width - 5.0),
        px(theme::CANVAS_TOP + bounds.top + bounds.height - 5.0),
    );
    let at = |dx: f32, dy: f32| point(handle.x + px(dx), handle.y + px(dy));

    // Two rows taller is free: while dragging the card already takes the snapped size and a
    // hint names it; nothing is saved before release.
    let taller = Rect {
        h: DEFAULT_H + 2,
        ..start
    };
    cx.simulate_mouse_down(handle, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(at(0.0, pitch_y * 2.0), MouseButton::Left, Modifiers::none());
    assert_eq!(rect(&hub, cx), Some(taller), "the card snaps live");
    let hint = hub.read_with(cx, |h, _| h.resize_hint());
    assert_eq!(hint.as_deref(), Some("4 × 9"));
    assert!(!layout_file.exists(), "nothing is saved before release");
    cx.simulate_mouse_up(at(0.0, pitch_y * 2.0), MouseButton::Left, Modifiers::none());
    assert_eq!(rect(&hub, cx), Some(taller), "release applies the size");
    assert_eq!(hub.read_with(cx, |h, _| h.resize_hint()), None);
    let saved = load_layout(&layout_file).unwrap().layout;
    assert_eq!(
        saved.card.iter().find(|p| p.id == "alpha").unwrap().rect(),
        taller
    );

    // One column wider reaches "beta": the card shows it and release rejects it.
    let handle = point(handle.x, handle.y + px(pitch_y * 2.0));
    cx.simulate_mouse_down(handle, MouseButton::Left, Modifiers::none());
    let wider = point(handle.x + px(pitch_x), handle.y);
    cx.simulate_mouse_move(wider, MouseButton::Left, Modifiers::none());
    assert_eq!(rect(&hub, cx).map(|r| r.w), Some(DEFAULT_W + 1));
    cx.simulate_mouse_up(wider, MouseButton::Left, Modifiers::none());
    assert_eq!(
        rect(&hub, cx),
        Some(taller),
        "a colliding resize is rejected"
    );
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
                toggle_action: None,
                images: false,
            })],
            buttons: Vec::new(),
            shortcuts: Vec::new(),
            refresh_secs: None,
            notice: None,
            side_panel: None,
            detail: Vec::new(),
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
        hub.add_card(CardState::with_sink("doc", "Doc", recorder.clone()), cx);
        hub.apply(document_card(true), window, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        std::mem::take(&mut *recorder.0.borrow_mut()),
        [Event::Resized(SizeClass::Compact)]
    );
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

/// Records that the window was asked to close.
#[derive(Default)]
struct CloseCalls(RefCell<usize>);

impl postil_app::chrome::WindowActions for CloseCalls {
    fn start_move(&self, _: &mut gpui::Window) {}
    fn start_resize(&self, _: &mut gpui::Window, _: gpui::ResizeEdge) {}
    fn minimize(&self, _: &mut gpui::Window) {}
    fn toggle_maximize(&self, _: &mut gpui::Window) {}
    fn close(&self, _: &mut gpui::Window) {
        *self.0.borrow_mut() += 1;
    }
}

#[gpui::test]
fn closing_from_the_topbar_sends_the_edit_still_pending(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().unwrap();
    let (hub, cx) =
        cx.add_window_view(|window, cx| Hub::open(Paths::under_home(home.path()), window, cx));
    let closes = Rc::new(CloseCalls::default());
    hub.update(cx, |hub, cx| hub.set_window_actions(closes.clone(), cx));
    let recorder = Rc::new(Recorder::default());
    hub.update_in(cx, |hub, window, cx| {
        hub.add_card(CardState::with_sink("doc", "Doc", recorder.clone()), cx);
        hub.apply(document_card(true), window, cx);
    });
    cx.run_until_parked();
    recorder.0.borrow_mut().clear();
    let editor = hub.read_with(cx, |hub, _| hub.cards[0].widgets.documents[&0].clone());
    cx.focus(&editor);
    cx.simulate_keystrokes("h i");
    assert!(recorder.0.borrow().is_empty(), "the debounce has not fired");

    let width = f32::from(cx.update(|window, _| window.viewport_size().width));
    cx.simulate_click(point(px(width - 20.0), px(17.0)), Modifiers::none());

    assert_eq!(*recorder.0.borrow(), [Event::TextChanged("hi".to_string())]);
    assert_eq!(*closes.0.borrow(), 1, "then the window closes");
}

#[gpui::test]
fn a_card_shown_at_runtime_receives_resized_compact(cx: &mut TestAppContext) {
    let home = tempfile::tempdir().unwrap();
    let (hub, cx) =
        cx.add_window_view(|window, cx| Hub::open(Paths::under_home(home.path()), window, cx));
    let recorder = Rc::new(Recorder::default());
    hub.update(cx, |hub, cx| {
        hub.show_card(CardState::with_sink("late", "Late", recorder.clone()), cx)
    });
    cx.run_until_parked();
    assert_eq!(
        std::mem::take(&mut *recorder.0.borrow_mut()),
        [Event::Resized(SizeClass::Compact)]
    );
}
