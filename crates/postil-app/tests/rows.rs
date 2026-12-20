//! Rows of a list: clicks, context menu and drag and drop.
//! Wrapped in `mod render` so the test paths are `render::...` as the acceptance list names them.

mod common;

mod render {
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};
    use postil_app::render::row_look;
    use postil_app::theme;
    use postil_host::{Button, Checkbox, ColorStyle, Component, DropPosition, Event, ItemsSpec};

    use crate::common::*;

    #[gpui::test]
    fn item_click_and_context_menu_emit_events(cx: &mut TestAppContext) {
        let mut with_menu = item("a");
        with_menu.menu = vec![button("rename"), button("delete")];
        let mut with_url = item("b");
        with_url.url = Some("file:///not-opened".to_string());
        let items = ItemsSpec {
            items: vec![with_menu, with_url, item("c")],
            reorderable: false,
            color_style: ColorStyle::Bar,
        };
        let (h, cx) = open(cx, card(vec![Component::Items(items)]));

        let row_a = find_by_click(&h, cx, clicked("a"));
        let row_c = find_by_click(&h, cx, clicked("c"));
        assert!(row_c.y > row_a.y);
        // A row with a url opens it (only http/https) and reports nothing.
        let between = point(
            px(120.0),
            px((f32::from(row_a.y) + f32::from(row_c.y)) / 2.0),
        );
        cx.simulate_click(between, Modifiers::none());
        assert!(h.recorder.take().is_empty());

        // Right click opens the menu; choosing an entry reports it with the item id.
        let reported = choose_menu_entries(&h, cx, row_a);

        let pair = |value: &str| ("a".to_string(), value.to_string());
        assert_eq!(
            reported,
            [pair("rename"), pair("delete")],
            "each entry reports the item id and its own button id"
        );
        assert!(
            h.hub.read_with(cx, |hub, _| hub.menu.is_none()),
            "choosing closes the menu"
        );
    }

    /// Opens the menu of the row at `row` and clicks down its entries until "delete" was chosen.
    /// Returns the (item, entry) pairs reported, one per entry.
    fn choose_menu_entries(
        h: &Harness,
        cx: &mut VisualTestContext,
        row: gpui::Point<gpui::Pixels>,
    ) -> Vec<(String, String)> {
        let open_menu = |cx: &mut VisualTestContext| {
            cx.simulate_mouse_down(row, MouseButton::Right, Modifiers::none());
            cx.simulate_mouse_up(row, MouseButton::Right, Modifiers::none());
        };
        open_menu(cx);
        assert!(h.hub.read_with(cx, |hub, _| hub.menu.is_some()));
        let mut reported: Vec<(String, String)> = Vec::new();
        for dy in (0..120).step_by(2) {
            if h.hub.read_with(cx, |hub, _| hub.menu.is_none()) {
                open_menu(cx);
            }
            let entry = point(row.x + px(20.0), row.y + px(dy as f32));
            cx.simulate_click(entry, Modifiers::none());
            for event in h.recorder.take() {
                if let Event::ItemMenu(f) = event {
                    reported.push((f.name, f.value));
                }
            }
            if reported.iter().any(|(_, value)| value == "delete") {
                break;
            }
        }
        reported.dedup();
        reported
    }

    #[gpui::test]
    fn items_drag_emits_dropped_event(cx: &mut TestAppContext) {
        let items = ItemsSpec {
            items: vec![item("a"), item("b"), item("c")],
            reorderable: true,
            color_style: ColorStyle::Bar,
        };
        let folder = Button {
            drop_target: true,
            ..button("inbox")
        };
        let (h, cx) = open(
            cx,
            card(vec![
                Component::Items(items),
                Component::Buttons(vec![folder]),
            ]),
        );
        let row_a = find_by_click(&h, cx, clicked("a"));
        let row_c = find_by_click(&h, cx, clicked("c"));

        // Drop on the top quarter of "c": before it, not onto it.
        let upper = point(row_c.x, row_c.y + px(6.0));
        drag(cx, row_a, upper);
        let events = h.recorder.take();
        let dropped = events.iter().find_map(|e| match e {
            Event::Dropped(d) => Some(d.clone()),
            _ => None,
        });
        let dropped = dropped.expect("a drop was reported");
        assert_eq!((dropped.item.as_str(), dropped.target.as_str()), ("a", "c"));
        assert_ne!(dropped.position, DropPosition::Onto);
        assert!(
            !events.iter().any(|e| matches!(e, Event::ItemClicked(_))),
            "a drag is not a click"
        );

        // Dropping on a chip that accepts drops reports `onto` with the button id.
        let chip = find_by_click(&h, cx, |events| {
            events
                .iter()
                .any(|e| matches!(e, Event::Action(a) if a == "inbox"))
        });
        drag(cx, row_a, chip);
        let onto = h.recorder.take().into_iter().find_map(|e| match e {
            Event::Dropped(d) => Some(d),
            _ => None,
        });
        let onto = onto.expect("the chip received the drop");
        assert_eq!((onto.item.as_str(), onto.target.as_str()), ("a", "inbox"));
        assert_eq!(onto.position, DropPosition::Onto);
    }

    fn list(items: Vec<postil_host::Item>) -> postil_host::Card {
        card(vec![Component::Items(ItemsSpec {
            items,
            reorderable: true,
            color_style: ColorStyle::Bar,
        })])
    }

    /// Row height in pixels, measured by clicking down from the row's first clickable point.
    fn row_height(
        h: &Harness,
        cx: &mut VisualTestContext,
        row: gpui::Point<gpui::Pixels>,
        id: &'static str,
    ) -> f32 {
        let mut last = 0.0;
        for dy in (0..120).step_by(2) {
            cx.simulate_click(point(row.x, row.y + px(dy as f32)), Modifiers::none());
            if !clicked(id)(&h.recorder.take()) {
                break;
            }
            last = dy as f32;
        }
        last
    }

    #[gpui::test]
    fn checkbox_click_sends_item_toggled_not_clicked(cx: &mut TestAppContext) {
        let mut task = item("a");
        task.checkbox = Some(Checkbox {
            checked: false,
            color: Some("vermelho".to_string()),
        });
        let (h, cx) = open(cx, list(vec![task, item("b")]));
        let row_a = find_by_click(&h, cx, clicked("a"));
        let row_b = find_by_click(&h, cx, clicked("b"));

        let mut found = None;
        'scan: for dy in (0..40).step_by(3) {
            for x in (20..200).step_by(3) {
                let at = point(px(x as f32), row_a.y + px(dy as f32));
                cx.simulate_click(at, Modifiers::none());
                let events = h.recorder.take();
                if events.iter().any(|e| matches!(e, Event::ItemToggled(_))) {
                    found = Some((at, events));
                    break 'scan;
                }
            }
        }
        let (at, events) = found.expect("a click on the box toggled the item");
        assert_eq!(events, [Event::ItemToggled("a".to_string())]);

        drag(cx, at, row_b);
        assert!(
            h.recorder.take().is_empty(),
            "the box neither drags the row nor clicks it"
        );
    }

    #[gpui::test]
    fn checkbox_click_keeps_card_shortcuts_working(cx: &mut TestAppContext) {
        let mut task = item("a");
        task.checkbox = Some(Checkbox {
            checked: false,
            color: None,
        });
        let mut shortcuts = list(vec![task]);
        shortcuts.shortcuts = vec![postil_host::Shortcut {
            keys: "ctrl+n".into(),
            action: "new".into(),
        }];
        let (h, cx) = open(cx, shortcuts);
        let row = find_by_click(&h, cx, clicked("a"));
        cx.simulate_click(point(px(300.0), px(3000.0)), Modifiers::none());
        cx.update(|window, cx| window.blur(cx));
        h.recorder.take();

        'scan: for dy in (0..40).step_by(3) {
            for x in (20..200).step_by(3) {
                cx.simulate_click(
                    point(px(x as f32), row.y + px(dy as f32)),
                    Modifiers::none(),
                );
                if h.recorder
                    .take()
                    .iter()
                    .any(|e| matches!(e, Event::ItemToggled(_)))
                {
                    break 'scan;
                }
            }
        }
        cx.simulate_keystrokes("ctrl-n");
        assert_eq!(h.recorder.actions(), ["new"]);
    }

    #[gpui::test]
    fn color_style_changes_row_tint(_: &mut TestAppContext) {
        let blue = theme::palette_color("azul");
        let look = |style| row_look(style, blue);
        assert_eq!(
            (look(ColorStyle::Bar).stripe, look(ColorStyle::Bar).tint),
            (blue, None)
        );
        assert_eq!(
            (look(ColorStyle::Both).stripe, look(ColorStyle::Both).tint),
            (blue, blue)
        );
        assert_eq!(
            (look(ColorStyle::Fill).stripe, look(ColorStyle::Fill).tint),
            (None, blue)
        );
        let plain = row_look(ColorStyle::Both, None);
        assert_eq!((plain.stripe, plain.tint), (None, None));
    }

    #[gpui::test]
    fn drop_in_row_middle_sends_onto_with_row_id(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, list(vec![item("a"), item("b"), item("c")]));
        let row_a = find_by_click(&h, cx, clicked("a"));
        let row_c = find_by_click(&h, cx, clicked("c"));
        let height = row_height(&h, cx, row_c, "c");

        drag(cx, row_a, point(row_c.x, row_c.y + px(height / 2.0)));
        let dropped = h.recorder.take().into_iter().find_map(|e| match e {
            Event::Dropped(d) => Some(d),
            _ => None,
        });
        let dropped = dropped.expect("the drop was reported");
        assert_eq!((dropped.item.as_str(), dropped.target.as_str()), ("a", "c"));
        assert_eq!(dropped.position, DropPosition::Onto);
    }
}
