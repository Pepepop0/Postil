use gpui::{Entity, Modifiers, MouseButton, Point, TestAppContext, VisualTestContext, point, px};
use postil_app::app::Hub;
use postil_app::grid::{DEFAULT_H, DEFAULT_W, Rect, load_layout};
use postil_app::theme;

use crate::fakes::Home;
use crate::support::{home_with, open};

const START: Rect = Rect {
    x: 0,
    y: 0,
    w: DEFAULT_W,
    h: DEFAULT_H,
};

fn two_cards() -> Home {
    home_with(&["alpha", "beta"], &["alpha", "beta"])
}

fn set_organize(hub: &Entity<Hub>, cx: &mut VisualTestContext, on: bool) {
    hub.update(cx, |hub, cx| hub.set_organize_mode(on, cx));
    cx.run_until_parked();
}

fn title_of_alpha() -> Point<gpui::Pixels> {
    point(px(theme::GRID_PADDING + 20.0), px(theme::CANVAS_TOP + 10.0))
}

/// The bottom-right corner of the first card, where the handle sits.
fn handle_of_alpha(hub: &Entity<Hub>, cx: &mut VisualTestContext) -> Point<gpui::Pixels> {
    let metrics = hub.read_with(cx, |hub, _| hub.metrics);
    let bounds = metrics.bounds(&START);
    point(
        px(theme::GRID_PADDING + bounds.left + bounds.width - 5.0),
        px(theme::CANVAS_TOP + bounds.top + bounds.height - 5.0),
    )
}

fn drag(cx: &mut VisualTestContext, from: Point<gpui::Pixels>, dx: f32, dy: f32) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    let to = point(from.x + px(dx), from.y + px(dy));
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
}

fn grid_rect(hub: &Entity<Hub>, cx: &mut VisualTestContext, id: &str) -> Option<Rect> {
    hub.read_with(cx, |hub, _| hub.grid.rect(id))
}

#[gpui::test]
fn handles_only_in_organize_mode(cx: &mut TestAppContext) {
    let home = two_cards();
    let (hub, cx) = open(cx, &home);
    let handle = handle_of_alpha(&hub, cx);
    let pitch_y = hub.read_with(cx, |hub, _| hub.metrics.row_height + hub.metrics.gap);

    // Off: neither the corner nor the header starts a drag.
    for grab in [handle, title_of_alpha()] {
        cx.simulate_mouse_down(grab, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(
            point(grab.x, grab.y + px(pitch_y * 2.0)),
            MouseButton::Left,
            Modifiers::none(),
        );
        assert!(hub.read_with(cx, |hub, _| hub.active_drag.is_none()));
        cx.simulate_mouse_up(grab, MouseButton::Left, Modifiers::none());
    }
    assert_eq!(grid_rect(&hub, cx, "alpha"), Some(START));

    // On: the corner resizes, with the size hint, and the header moves.
    set_organize(&hub, cx, true);
    cx.simulate_mouse_down(handle, MouseButton::Left, Modifiers::none());
    let lower = point(handle.x, handle.y + px(pitch_y * 2.0));
    cx.simulate_mouse_move(lower, MouseButton::Left, Modifiers::none());
    assert_eq!(
        hub.read_with(cx, |h, _| h.resize_hint()).as_deref(),
        Some("4 × 9")
    );
    cx.simulate_mouse_up(lower, MouseButton::Left, Modifiers::none());
    assert_eq!(
        grid_rect(&hub, cx, "alpha").map(|r| r.h),
        Some(DEFAULT_H + 2)
    );

    cx.simulate_mouse_down(title_of_alpha(), MouseButton::Left, Modifiers::none());
    assert!(hub.read_with(cx, |hub, _| hub.moving("alpha")));
    cx.simulate_mouse_up(title_of_alpha(), MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn esc_exits_and_expanded_card_collapses(cx: &mut TestAppContext) {
    let home = two_cards();
    let (hub, cx) = open(cx, &home);
    hub.update(cx, |hub, cx| hub.expand_card("alpha", cx));
    cx.run_until_parked();
    assert_eq!(
        hub.read_with(cx, |hub, _| hub.expanded_id().map(String::from))
            .as_deref(),
        Some("alpha")
    );

    set_organize(&hub, cx, true);
    assert_eq!(
        hub.read_with(cx, |hub, _| hub.expanded_id().map(String::from)),
        None
    );
    assert!(hub.read_with(cx, |hub, _| hub.organize_mode()));

    // A card cannot be expanded while organizing.
    hub.update(cx, |hub, cx| hub.expand_card("alpha", cx));
    assert_eq!(
        hub.read_with(cx, |hub, _| hub.expanded_id().map(String::from)),
        None
    );

    cx.simulate_keystrokes("escape");
    assert!(!hub.read_with(cx, |hub, _| hub.organize_mode()));
}

#[gpui::test]
fn concluir_button_leaves_the_mode(cx: &mut TestAppContext) {
    let home = two_cards();
    let (hub, cx) = open(cx, &home);
    set_organize(&hub, cx, true);
    let size = cx.update(|window, _| window.viewport_size());
    let (w, h) = (f32::from(size.width), f32::from(size.height));
    // The pill is 344 x 40, 24 px above the bottom; the button is 76 wide, 6 px from its edge.
    let button = point(px(w / 2.0 + 172.0 - 6.0 - 38.0), px(h - 24.0 - 20.0));
    cx.simulate_click(button, Modifiers::none());
    assert!(!hub.read_with(cx, |hub, _| hub.organize_mode()));
}

#[gpui::test]
fn drag_snaps_to_grid_and_saves(cx: &mut TestAppContext) {
    let home = two_cards();
    let layout_file = home.paths().layout_file();
    let (hub, cx) = open(cx, &home);
    set_organize(&hub, cx, true);
    let metrics = hub.read_with(cx, |hub, _| hub.metrics);
    let (pitch_x, pitch_y) = (
        metrics.col_width + metrics.gap,
        metrics.row_height + metrics.gap,
    );
    assert!(!layout_file.exists());

    // Mid-drag the source slot stays put and the proposal is already snapped.
    let grab = title_of_alpha();
    cx.simulate_mouse_down(grab, MouseButton::Left, Modifiers::none());
    let target = point(
        grab.x + px(pitch_x * 0.2),
        grab.y + px(pitch_y * (DEFAULT_H as f32 + 0.2)),
    );
    cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::none());
    let moved = Rect {
        y: DEFAULT_H,
        ..START
    };
    assert_eq!(grid_rect(&hub, cx, "alpha"), Some(START));
    let proposal = hub.read_with(cx, |hub, _| {
        hub.active_drag.as_ref().and_then(|a| a.proposal)
    });
    assert_eq!(proposal, Some(moved), "snapped to whole cells");
    assert!(!layout_file.exists(), "nothing is saved before the drop");

    cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::none());
    assert_eq!(grid_rect(&hub, cx, "alpha"), Some(moved));
    let saved = load_layout(&layout_file).unwrap().layout;
    let alpha = saved.card.iter().find(|p| p.id == "alpha").unwrap();
    assert_eq!(alpha.rect(), moved);
}

#[gpui::test]
fn is_off_after_restart(cx: &mut TestAppContext) {
    let home = two_cards();
    {
        let (hub, vcx) = open(cx, &home);
        set_organize(&hub, vcx, true);
        assert!(hub.read_with(vcx, |hub, _| hub.organize_mode()));
        // Leaving the mode writes nothing about it either.
        drag(vcx, title_of_alpha(), 0.0, 0.0);
    }
    let (restarted, vcx) = open(cx, &home);
    assert!(!restarted.read_with(vcx, |hub, _| hub.organize_mode()));
    for file in ["app.toml", "layout.toml", "extensions.toml"] {
        let text = home.read_config_file(file).unwrap_or_default();
        assert!(!text.contains("organize"), "{file}: {text}");
    }
}

#[gpui::test]
fn drag_follows_the_pointer_over_another_card(cx: &mut TestAppContext) {
    let home = two_cards();
    let (hub, cx) = open(cx, &home);
    set_organize(&hub, cx, true);
    let metrics = hub.read_with(cx, |hub, _| hub.metrics);
    let (pitch_x, pitch_y) = (
        metrics.col_width + metrics.gap,
        metrics.row_height + metrics.gap,
    );

    // The pointer ends inside the body of "beta", which sits to the right of "alpha".
    let grab = title_of_alpha();
    cx.simulate_mouse_down(grab, MouseButton::Left, Modifiers::none());
    let over_beta = point(grab.x + px(pitch_x * 4.0), grab.y + px(pitch_y * 3.0));
    cx.simulate_mouse_move(over_beta, MouseButton::Left, Modifiers::none());
    let proposal = hub.read_with(cx, |hub, _| {
        hub.active_drag.as_ref().and_then(|a| a.proposal)
    });
    assert_eq!(
        proposal,
        Some(Rect {
            x: 4,
            y: 3,
            ..START
        })
    );

    // And on to a free spot below it.
    let free = point(grab.x + px(pitch_x * 4.0), grab.y + px(pitch_y * 8.0));
    cx.simulate_mouse_move(free, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(free, MouseButton::Left, Modifiers::none());
    assert_eq!(
        grid_rect(&hub, cx, "alpha"),
        Some(Rect {
            x: 4,
            y: 8,
            ..START
        })
    );
}

#[gpui::test]
fn shrinking_follows_the_pointer_into_the_card(cx: &mut TestAppContext) {
    let home = two_cards();
    let (hub, cx) = open(cx, &home);
    set_organize(&hub, cx, true);
    let pitch_y = hub.read_with(cx, |hub, _| hub.metrics.row_height + hub.metrics.gap);
    let handle = handle_of_alpha(&hub, cx);

    cx.simulate_mouse_down(handle, MouseButton::Left, Modifiers::none());
    let inside = point(handle.x, handle.y - px(pitch_y * 2.0));
    cx.simulate_mouse_move(inside, MouseButton::Left, Modifiers::none());
    assert_eq!(
        hub.read_with(cx, |h, _| h.resize_hint()).as_deref(),
        Some("4 × 5")
    );
    cx.simulate_mouse_up(inside, MouseButton::Left, Modifiers::none());
    assert_eq!(
        grid_rect(&hub, cx, "alpha").map(|r| r.h),
        Some(DEFAULT_H - 2)
    );
}
