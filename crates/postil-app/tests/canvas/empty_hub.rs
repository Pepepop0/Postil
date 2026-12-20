use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};
use postil_app::app::{CardState, Hub};
use postil_app::settings::Page;

use crate::support::{home_with, open};

/// Clicks down the middle of the canvas until something opens Settings.
fn press_the_button(hub: &gpui::Entity<Hub>, cx: &mut VisualTestContext) -> bool {
    let size = cx.update(|window, _| window.viewport_size());
    let x = f32::from(size.width) / 2.0;
    for y in (150..f32::from(size.height) as i32).step_by(3) {
        cx.simulate_click(point(px(x), px(y as f32)), Modifiers::none());
        if hub.read_with(cx, |hub, _| hub.settings_open()) {
            return true;
        }
    }
    false
}

#[gpui::test]
fn shows_start_guide_and_opens_settings(cx: &mut TestAppContext) {
    let home = home_with(&["alpha"], &[]);
    let (hub, cx) = open(cx, &home);
    assert!(hub.read_with(cx, |hub, _| hub.shows_start_guide()));

    assert!(press_the_button(&hub, cx), "the guide has a button");
    let view = hub.read_with(cx, |hub, _| hub.settings_view()).unwrap();
    assert_eq!(
        view.read_with(cx, |view, _| view.page().clone()),
        Page::Extensions
    );
    cx.simulate_keystrokes("escape");
    assert!(!hub.read_with(cx, |hub, _| hub.settings_open()));

    // The guide goes away as soon as a card exists, and its button with it.
    hub.update(cx, |hub, cx| {
        hub.add_card(
            CardState::with_sink("c", "Card", std::rc::Rc::new(Sink)),
            cx,
        )
    });
    cx.run_until_parked();
    assert!(!hub.read_with(cx, |hub, _| hub.shows_start_guide()));
    assert!(!press_the_button(&hub, cx), "no guide, no button");
}

struct Sink;

impl postil_app::render::CommandSink for Sink {
    fn send(&self, _: postil_host::Command) {}
}
