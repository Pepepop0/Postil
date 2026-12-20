//! Reading mode: a double click on the rendered document sends the toggle action.

mod common;

mod markdown_view {
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, point, px};
    use postil_host::{Component, MarkdownDoc};

    use crate::common::*;

    fn reading(toggle: Option<&str>) -> postil_host::Card {
        card(vec![Component::Markdown(MarkdownDoc {
            source: "um texto\n\noutro".to_string(),
            editable: false,
            toggle_action: toggle.map(str::to_string),
            images: false,
        })])
    }

    fn press(cx: &mut gpui::VisualTestContext, clicks: usize) {
        let position = point(px(60.0), px(120.0));
        cx.simulate_event(MouseDownEvent {
            position,
            button: MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count: clicks,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position,
            button: MouseButton::Left,
            modifiers: Modifiers::none(),
            click_count: clicks,
        });
    }

    #[gpui::test]
    fn double_click_sends_toggle(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, reading(Some("toggle")));
        press(cx, 1);
        assert!(h.recorder.actions().is_empty(), "one click does nothing");
        press(cx, 2);
        assert_eq!(h.recorder.actions(), ["toggle"]);
    }

    #[gpui::test]
    fn double_click_without_toggle_action_sends_nothing(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, reading(None));
        press(cx, 2);
        assert!(h.recorder.take().is_empty());
    }
}
