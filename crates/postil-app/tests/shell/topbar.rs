use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, Pixels, Point, ResizeEdge, TestAppContext,
    VisualTestContext, Window, point, px,
};
use postil_app::app::Hub;
use postil_app::chrome::WindowActions;
use postil_app::paths::Paths;

/// What the shell asked of the window, in order.
#[derive(Default)]
struct Calls(RefCell<Vec<String>>);

impl Calls {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.borrow_mut())
    }

    fn push(&self, call: impl Into<String>) {
        self.0.borrow_mut().push(call.into());
    }
}

impl WindowActions for Calls {
    fn start_move(&self, _: &mut Window) {
        self.push("move");
    }

    fn start_resize(&self, _: &mut Window, edge: ResizeEdge) {
        self.push(format!("resize {edge:?}"));
    }

    fn minimize(&self, _: &mut Window) {
        self.push("minimize");
    }

    fn toggle_maximize(&self, _: &mut Window) {
        self.push("maximize");
    }

    fn close(&self, _: &mut Window) {
        self.push("close");
    }
}

struct Shell {
    hub: Entity<Hub>,
    calls: Rc<Calls>,
    width: f32,
    height: f32,
    _home: tempfile::TempDir,
}

const BAR_HEIGHT: f32 = 34.0;
const BAR_CENTER: f32 = BAR_HEIGHT / 2.0;
/// Distances from the right edge to the center of each button: controls are 24 px wide with
/// an 8 px margin, then a 16 px gap, then the icon group at a 26 px pitch.
const CLOSE_FROM_RIGHT: f32 = 20.0;
const MAXIMIZE_FROM_RIGHT: f32 = 44.0;
const MINIMIZE_FROM_RIGHT: f32 = 68.0;
const BELL_FROM_RIGHT: f32 = 108.0;
const SETTINGS_FROM_RIGHT: f32 = 134.0;
const SEARCH_FROM_RIGHT: f32 = 160.0;

fn open(cx: &mut TestAppContext) -> (Shell, &mut VisualTestContext) {
    let home = tempfile::tempdir().unwrap();
    let paths = Paths::under_home(home.path());
    let (hub, cx) = cx.add_window_view(|window, cx| Hub::open(paths, window, cx));
    let calls = Rc::new(Calls::default());
    hub.update(cx, |hub, cx| hub.set_window_actions(calls.clone(), cx));
    cx.run_until_parked();
    let size = cx.update(|window, _| window.viewport_size());
    let shell = Shell {
        hub,
        calls,
        width: f32::from(size.width),
        height: f32::from(size.height),
        _home: home,
    };
    (shell, cx)
}

/// The dialogs the bar opened since the last call. They cover the bar, so each one is
/// reported and closed here.
fn take_dispatched(shell: &Shell, cx: &mut VisualTestContext) -> Vec<&'static str> {
    let (palette, settings) = shell
        .hub
        .read_with(cx, |hub, _| (hub.palette_open(), hub.settings_open()));
    let seen: Vec<&'static str> = [(palette, "palette"), (settings, "settings")]
        .into_iter()
        .filter_map(|(open, name)| open.then_some(name))
        .collect();
    if !seen.is_empty() {
        cx.simulate_keystrokes("escape");
    }
    seen
}

fn bar_point(shell: &Shell, from_right: f32) -> Point<Pixels> {
    point(px(shell.width - from_right), px(BAR_CENTER))
}

#[gpui::test]
fn buttons_call_window_actions(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    for (from_right, call) in [
        (MINIMIZE_FROM_RIGHT, "minimize"),
        (MAXIMIZE_FROM_RIGHT, "maximize"),
        (CLOSE_FROM_RIGHT, "close"),
    ] {
        cx.simulate_click(bar_point(&shell, from_right), Modifiers::none());
        assert_eq!(shell.calls.take(), [call]);
    }
}

#[gpui::test]
fn search_icon_opens_palette(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    cx.simulate_click(bar_point(&shell, SEARCH_FROM_RIGHT), Modifiers::none());
    assert_eq!(take_dispatched(&shell, cx), ["palette"]);
    assert!(!shell.hub.read_with(cx, |hub, _| hub.palette_open()));
}

#[gpui::test]
fn settings_icon_opens_settings_and_the_bell_is_inert(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    cx.simulate_click(bar_point(&shell, SETTINGS_FROM_RIGHT), Modifiers::none());
    assert_eq!(take_dispatched(&shell, cx), ["settings"]);

    cx.simulate_click(bar_point(&shell, BELL_FROM_RIGHT), Modifiers::none());
    assert!(take_dispatched(&shell, cx).is_empty());
    assert!(shell.calls.take().is_empty());
}

fn press(cx: &mut VisualTestContext, at: Point<Pixels>, click_count: usize) {
    cx.simulate_event(MouseDownEvent {
        position: at,
        button: MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count,
        first_mouse: false,
    });
}

#[gpui::test]
fn drag_area_starts_move_and_double_click_toggles_maximize(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let middle = point(px(shell.width / 2.0), px(BAR_CENTER));

    // A plain click does not move the window.
    cx.simulate_click(middle, Modifiers::none());
    assert!(shell.calls.take().is_empty());

    // Pressing and then moving hands the pointer to the compositor, once.
    cx.simulate_mouse_down(middle, MouseButton::Left, Modifiers::none());
    let moved = point(middle.x + px(10.0), middle.y);
    cx.simulate_mouse_move(moved, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(
        point(moved.x + px(10.0), moved.y),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(shell.calls.take(), ["move"]);
    cx.simulate_mouse_up(moved, MouseButton::Left, Modifiers::none());

    // A double click maximizes, and does not start a move.
    press(cx, middle, 1);
    press(cx, middle, 2);
    assert_eq!(shell.calls.take(), ["maximize"]);
}

#[gpui::test]
fn edges_start_resize(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    let (w, h) = (shell.width, shell.height);
    let zones = [
        (point(px(w / 2.0), px(2.0)), ResizeEdge::Top),
        (point(px(w / 2.0), px(h - 2.0)), ResizeEdge::Bottom),
        (point(px(2.0), px(h / 2.0)), ResizeEdge::Left),
        (point(px(w - 2.0), px(h / 2.0)), ResizeEdge::Right),
        (point(px(2.0), px(2.0)), ResizeEdge::TopLeft),
        (point(px(w - 2.0), px(2.0)), ResizeEdge::TopRight),
        (point(px(2.0), px(h - 2.0)), ResizeEdge::BottomLeft),
        (point(px(w - 2.0), px(h - 2.0)), ResizeEdge::BottomRight),
    ];
    for (at, edge) in zones {
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        assert_eq!(shell.calls.take(), [format!("resize {edge:?}")], "{edge:?}");
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    }

    // Seven pixels in is the content, not an edge.
    cx.simulate_mouse_down(
        point(px(w / 2.0), px(h - 8.0)),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert!(shell.calls.take().is_empty());
    let _ = &shell.hub;
}

#[gpui::test]
fn has_no_avatar_or_workspace_tabs(cx: &mut TestAppContext) {
    let (shell, cx) = open(cx);
    // Sweep the whole bar; the only things that react to a click are the five buttons.
    let mut outcomes: Vec<(String, f32)> = Vec::new();
    let mut x = 10.0;
    while x < shell.width - 10.0 {
        cx.simulate_click(point(px(x), px(BAR_CENTER)), Modifiers::none());
        let mut reacted: Vec<String> = shell.calls.take();
        reacted.extend(take_dispatched(&shell, cx).into_iter().map(String::from));
        for name in reacted {
            if outcomes.last().is_none_or(|(last, _)| *last != name) {
                outcomes.push((name, x));
            }
        }
        x += 2.0;
    }
    let names: Vec<&str> = outcomes.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(
        names,
        ["palette", "settings", "minimize", "maximize", "close"]
    );
    let first = outcomes[0].1;
    assert!(
        first > shell.width - 190.0,
        "the left side of the bar is empty: the first button is at {first}"
    );
}
