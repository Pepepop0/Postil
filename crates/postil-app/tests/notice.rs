//! The toast of a card: shown for 5 s, replaced by a newer one, its button sends an action.
//! Wrapped in `mod render` so the test paths are `render::...` as the acceptance list names them.

mod common;

mod render {
    use std::time::Duration;

    use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};
    use postil_app::theme;
    use postil_host::{Card, Notice};

    use crate::common::*;

    fn with_notice(text: &str, action: Option<&str>) -> Card {
        let mut notified = card(Vec::new());
        notified.notice = Some(Notice {
            text: text.to_string(),
            action: action.map(button),
        });
        notified
    }

    fn shown(h: &Harness, cx: &mut VisualTestContext) -> Option<String> {
        h.hub.read_with(cx, |hub, _| {
            hub.cards[0].notice.as_ref().map(|n| n.text.clone())
        })
    }

    fn wait(cx: &mut VisualTestContext, seconds: f32) {
        cx.executor()
            .advance_clock(Duration::from_secs_f32(seconds));
        cx.run_until_parked();
    }

    /// Clicks around the right end of the toast, at the bottom of the card, until an action
    /// is reported.
    fn click_toast_button(h: &Harness, cx: &mut VisualTestContext) -> Vec<String> {
        let bounds = h.hub.read_with(cx, |hub, _| {
            let rect = hub.grid.rect("c").expect("the card is placed");
            hub.metrics.bounds(&rect)
        });
        let right = theme::GRID_PADDING + bounds.left + bounds.width - theme::CARD_PAD_X;
        let bottom = theme::GRID_PADDING + bounds.top + bounds.height - theme::CARD_PAD_Y;
        for dy in (4..40).step_by(3) {
            for dx in (8..80).step_by(6) {
                let at = point(px(right - dx as f32), px(bottom - dy as f32));
                cx.simulate_click(at, Modifiers::none());
                let actions = h.recorder.actions();
                if !actions.is_empty() {
                    return actions;
                }
            }
        }
        Vec::new()
    }

    #[gpui::test]
    fn notice_shows_and_action_sends_action(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, card(Vec::new()));
        assert_eq!(shown(&h, cx), None);

        apply(&h, cx, with_notice("Nota apagada", Some("undo")));
        assert_eq!(shown(&h, cx).as_deref(), Some("Nota apagada"));

        // A card that carries no notice never hides the visible one.
        apply(&h, cx, card(Vec::new()));
        assert_eq!(shown(&h, cx).as_deref(), Some("Nota apagada"));

        assert_eq!(click_toast_button(&h, cx), ["undo"]);
        assert_eq!(shown(&h, cx), None, "using the button closes the toast");
    }

    #[gpui::test]
    fn reload_drops_the_notice(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, card(Vec::new()));
        apply(&h, cx, with_notice("Nota apagada", Some("undo")));
        h.hub.update_in(cx, |hub, window, cx| {
            let failed = postil_host::Update {
                extension: "c".to_string(),
                result: Err("boom".to_string()),
            };
            hub.apply(failed, window, cx)
        });
        cx.run_until_parked();
        assert!(shown(&h, cx).is_some(), "an error keeps the notice");
        for y in (30..200).step_by(3) {
            for x in (20..200).step_by(6) {
                cx.simulate_click(point(px(x as f32), px(y as f32)), Modifiers::none());
            }
        }
        assert_eq!(shown(&h, cx), None, "reload takes the undo away");
    }

    #[gpui::test]
    fn notice_expires_after_five_seconds(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, with_notice("Feito", None));
        wait(cx, 4.9);
        assert!(shown(&h, cx).is_some());
        wait(cx, 0.2);
        assert_eq!(shown(&h, cx), None);
    }

    #[gpui::test]
    fn notice_is_replaced_by_newer(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, with_notice("primeiro", None));
        wait(cx, 3.0);
        apply(&h, cx, with_notice("segundo", None));
        assert_eq!(shown(&h, cx).as_deref(), Some("segundo"));

        // The first notice's timer fires here and must not take the second one down.
        wait(cx, 3.0);
        assert_eq!(shown(&h, cx).as_deref(), Some("segundo"));
        wait(cx, 2.1);
        assert_eq!(shown(&h, cx), None);
    }
}
