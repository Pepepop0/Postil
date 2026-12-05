use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use postil_app::app::Hub;
use postil_app::grid::{Layout, Rect, load_layout};
use postil_app::paths::Paths;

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
    let saved: Layout = load_layout(&layout_file).unwrap();
    let alpha = saved.card.iter().find(|p| p.id == "alpha").unwrap();
    assert_eq!(alpha.rect(), moved);
}
