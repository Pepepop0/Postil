//! Rows of a list: clicks, context menu and drag and drop.
//! Wrapped in `mod render` so the test paths are `render::...` as the acceptance list names them.

mod common;

mod render {
    use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};
    use postil_host::{Button, ColorStyle, Component, DropPosition, Event, ItemsSpec};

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

        // Drop on the lower quarter of "c": after it.
        let lower = point(row_c.x, row_c.y + px(12.0));
        drag(cx, row_a, lower);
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
}
