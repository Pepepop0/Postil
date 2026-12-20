//! The expanded card: size class events, topbar path, side panel and the two columns.
//! Wrapped in `mod`s so the test paths are `sidebar::...`, `expanded::...`, `extensions::...`.

mod common;

use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};
use postil_app::app::Hub;
use postil_app::paths::Paths;
use postil_host::{Card, ColorStyle, Component, Event, ItemsSpec, Node, SidePanel, SizeClass};

use crate::common::*;

fn node(id: &str, depth: u32) -> Node {
    Node {
        id: id.to_string(),
        label: format!("Node {id}"),
        depth,
        count: None,
        dot: None,
        selected: false,
        expanded: false,
        drop_target: false,
    }
}

fn items(ids: &[&str]) -> Component {
    Component::Items(ItemsSpec {
        items: ids.iter().map(|id| item(id)).collect(),
        reorderable: false,
        color_style: ColorStyle::Bar,
    })
}

fn with_panel(nodes: Vec<Node>) -> Card {
    Card {
        side_panel: Some(SidePanel {
            title: "Panel".to_string(),
            nodes,
        }),
        ..card(vec![items(&["row"])])
    }
}

fn expand(h: &Harness, cx: &mut VisualTestContext) {
    h.hub.update(cx, |hub, cx| hub.expand_card("c", cx));
    cx.run_until_parked();
}

fn toggle(h: &Harness, cx: &mut VisualTestContext) -> Option<bool> {
    h.hub
        .read_with(cx, |hub, cx| hub.topbar.read(cx).panel_toggle())
}

fn collapse(h: &Harness, cx: &mut VisualTestContext) {
    h.hub.update(cx, |hub, cx| hub.collapse_card(cx));
    cx.run_until_parked();
}

/// Clicks down the column at `x` and returns the first y whose click produced an event `wanted`
/// accepts, and every event seen on the way.
fn scan_x(
    h: &Harness,
    cx: &mut VisualTestContext,
    x: f32,
    wanted: impl Fn(&Event) -> bool,
) -> Option<f32> {
    for y in (40..700).step_by(2) {
        cx.simulate_click(point(px(x), px(y as f32)), Modifiers::none());
        if h.recorder.take().iter().any(&wanted) {
            return Some(y as f32);
        }
    }
    None
}

fn node_clicked(id: &'static str) -> impl Fn(&Event) -> bool {
    move |event| matches!(event, Event::NodeClicked(n) if n == id)
}

mod sidebar {
    use super::*;
    use postil_app::panel::panel_rows;
    use postil_app::theme;
    use postil_host::{Drop, DropPosition};

    fn tree() -> Vec<Node> {
        vec![node("a", 0), node("b", 1), node("c", 0)]
    }

    #[gpui::test]
    fn panel_shows_only_when_card_expanded(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, with_panel(tree()));
        assert_eq!(scan_x(&h, cx, 120.0, node_clicked("a")), None);
        assert_eq!(toggle(&h, cx), None);

        expand(&h, cx);
        assert!(scan_x(&h, cx, 120.0, node_clicked("a")).is_some());
        assert_eq!(toggle(&h, cx), Some(true));

        // Folding hides the panel and keeps the toggle, which now reads "closed".
        h.hub
            .update(cx, |hub, cx| hub.set_sidebar_collapsed("c", true, cx));
        cx.run_until_parked();
        assert_eq!(scan_x(&h, cx, 120.0, node_clicked("a")), None);
        assert_eq!(toggle(&h, cx), Some(false));

        collapse(&h, cx);
        assert_eq!(toggle(&h, cx), None);
    }

    #[gpui::test]
    fn tree_click_sends_node_clicked_and_toggle_sends_node_toggled(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, with_panel(tree()));
        expand(&h, cx);
        let y = scan_x(&h, cx, 120.0, node_clicked("a")).expect("label of a");

        // The chevron of the parent toggles it and does not click it.
        cx.simulate_click(point(px(16.0), px(y)), Modifiers::none());
        assert_eq!(h.recorder.take(), [Event::NodeToggled("a".to_string())]);

        // The leaf "b" has no chevron: its slot does nothing.
        let leaf = scan_x(&h, cx, 120.0, node_clicked("b")).expect("label of b");
        cx.simulate_click(point(px(32.0), px(leaf)), Modifiers::none());
        assert!(h.recorder.take().is_empty());
    }

    #[gpui::test]
    fn indent_count_and_dot_follow_node_data(cx: &mut TestAppContext) {
        let mut parent = node("a", 0);
        parent.count = Some(42);
        parent.dot = Some("azul".to_string());
        parent.selected = true;
        parent.expanded = true;
        let mut child = node("b", 2);
        child.dot = Some("not-in-palette".to_string());
        let rows = panel_rows(&[parent, child.clone(), node("c", 0)]);

        assert_eq!(rows[0].indent, 0.0);
        assert_eq!(rows[0].count.as_deref(), Some("42"));
        assert_eq!(rows[0].dot, theme::palette_color("azul"));
        assert!(rows[0].selected);
        assert_eq!(rows[0].chevron, Some(true), "the next node is deeper");
        assert_eq!(rows[1].indent, 32.0, "16 px per depth level");
        assert_eq!(rows[1].dot, None, "an unknown palette id draws no dot");
        assert_eq!(rows[1].chevron, None, "the next node is shallower");
        assert_eq!(rows[2].chevron, None, "the last node has no children");

        // The same data renders without trouble.
        let mut card = with_panel(vec![node("a", 0), child]);
        card.side_panel.as_mut().unwrap().nodes[0].count = Some(7);
        let (h, cx) = open(cx, card);
        expand(&h, cx);
        assert!(scan_x(&h, cx, 120.0, node_clicked("a")).is_some());
    }

    #[gpui::test]
    fn drop_on_node_sends_onto_with_node_id(cx: &mut TestAppContext) {
        let mut folder = node("folder", 0);
        folder.drop_target = true;
        let (h, cx) = open(cx, with_panel(vec![node("plain", 0), folder]));
        expand(&h, cx);
        let from_y = scan_x(
            &h,
            cx,
            400.0,
            |e| matches!(e, Event::ItemClicked(i) if i == "row"),
        )
        .expect("the list row");
        let to_y = scan_x(&h, cx, 120.0, node_clicked("folder")).expect("the folder node");

        drag(cx, point(px(400.0), px(from_y)), point(px(120.0), px(to_y)));
        assert_eq!(
            h.recorder.take(),
            [Event::Dropped(Drop {
                item: "row".to_string(),
                target: "folder".to_string(),
                position: DropPosition::Onto,
            })]
        );

        // A node that is not a drop target ignores the drop.
        let plain_y = scan_x(&h, cx, 120.0, node_clicked("plain")).expect("the plain node");
        drag(
            cx,
            point(px(400.0), px(from_y)),
            point(px(120.0), px(plain_y)),
        );
        assert!(h.recorder.take().is_empty());
    }

    #[gpui::test]
    fn panel_vanishes_when_extension_stops_sending_it(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, with_panel(tree()));
        expand(&h, cx);
        assert!(scan_x(&h, cx, 120.0, node_clicked("a")).is_some());

        apply(&h, cx, card(vec![items(&["row"])]));
        assert_eq!(scan_x(&h, cx, 120.0, node_clicked("a")), None);
        assert_eq!(toggle(&h, cx), None);
        assert!(h.hub.read_with(cx, |hub, _| hub.expanded_panel().is_none()));
    }

    fn open_at<'a>(
        cx: &'a mut TestAppContext,
        home: &std::path::Path,
    ) -> (gpui::Entity<Hub>, &'a mut VisualTestContext) {
        let paths = Paths::under_home(home);
        cx.add_window_view(move |window, cx| Hub::open(paths, window, cx))
    }

    #[gpui::test]
    fn collapse_is_remembered(cx: &mut TestAppContext) {
        let home = tempfile::tempdir().unwrap();
        let paths = Paths::under_home(home.path());
        std::fs::create_dir_all(&paths.config).unwrap();
        std::fs::write(paths.app_file(), "future_key = \"kept\"\n").unwrap();

        let (hub, vcx) = open_at(cx, home.path());
        assert!(!hub.read_with(vcx, |hub, _| hub.sidebar_collapsed("c")));
        hub.update(vcx, |hub, cx| hub.set_sidebar_collapsed("c", true, cx));
        hub.update(vcx, |hub, cx| hub.set_sidebar_collapsed("other", true, cx));
        hub.update(vcx, |hub, cx| hub.set_sidebar_collapsed("other", false, cx));

        // A new hub over the same folders is a restart.
        let (restarted, vcx) = open_at(cx, home.path());
        assert!(restarted.read_with(vcx, |hub, _| hub.sidebar_collapsed("c")));
        assert!(!restarted.read_with(vcx, |hub, _| hub.sidebar_collapsed("other")));
        let saved = std::fs::read_to_string(paths.app_file()).unwrap();
        assert!(
            saved.contains("future_key"),
            "unknown keys survive: {saved}"
        );

        restarted.update(vcx, |hub, cx| hub.set_sidebar_collapsed("c", false, cx));
        let saved = std::fs::read_to_string(paths.app_file()).unwrap();
        assert!(!saved.contains("sidebar_collapsed"), "{saved}");
    }
}

mod expanded {
    use super::*;
    use postil_app::panel::{BodyColumns, column_widths};

    fn two_columns() -> Card {
        Card {
            detail: vec![items(&["detail"])],
            ..card(vec![items(&["list"])])
        }
    }

    fn clicked_item(id: &'static str) -> impl Fn(&Event) -> bool {
        move |event| matches!(event, Event::ItemClicked(i) if i == id)
    }

    #[gpui::test]
    fn columns_when_expanded_single_when_compact(cx: &mut TestAppContext) {
        let card = two_columns();
        assert_eq!(
            BodyColumns::for_card(&card, false, 1400.0),
            BodyColumns::Single
        );
        let wide = BodyColumns::for_card(&card, true, 1400.0);
        assert_eq!(
            wide,
            BodyColumns::Two {
                list: column_widths(1400.0)
            }
        );
        assert_eq!(column_widths(500.0), 380.0);
        assert_eq!(column_widths(3000.0), 540.0);
        let no_detail = Card {
            detail: Vec::new(),
            ..two_columns()
        };
        assert_eq!(
            BodyColumns::for_card(&no_detail, true, 1400.0),
            BodyColumns::Single
        );

        let (h, cx) = open(cx, card);
        assert!(scan_x(&h, cx, 100.0, clicked_item("list")).is_some());
        assert_eq!(
            scan_x(&h, cx, 800.0, clicked_item("detail")),
            None,
            "compact ignores detail"
        );

        expand(&h, cx);
        assert!(scan_x(&h, cx, 100.0, clicked_item("list")).is_some());
        assert!(scan_x(&h, cx, 800.0, clicked_item("detail")).is_some());
        assert_eq!(scan_x(&h, cx, 800.0, clicked_item("list")), None);

        collapse(&h, cx);
        assert_eq!(scan_x(&h, cx, 800.0, clicked_item("detail")), None);
    }

    #[gpui::test]
    fn topbar_path_follows_expansion(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, card(vec![items(&["row"])]));
        let path = |h: &Harness, cx: &mut VisualTestContext| {
            h.hub.read_with(cx, |hub, cx| {
                hub.topbar.read(cx).path().map(|p| p.to_string())
            })
        };
        assert_eq!(path(&h, cx), None);

        expand(&h, cx);
        assert_eq!(path(&h, cx).as_deref(), Some("Hub › Card"));

        // A new title from the extension updates the path.
        apply(
            &h,
            cx,
            Card {
                title: "Renamed".to_string(),
                ..card(Vec::new())
            },
        );
        assert_eq!(path(&h, cx).as_deref(), Some("Hub › Renamed"));

        collapse(&h, cx);
        assert_eq!(path(&h, cx), None);

        expand(&h, cx);
        // A press inside the card focuses it, so the key reaches its handler.
        cx.simulate_click(point(px(800.0), px(500.0)), Modifiers::none());
        cx.simulate_keystrokes("escape");
        assert_eq!(
            h.hub
                .read_with(cx, |hub, _| hub.expanded_id().map(str::to_string)),
            None
        );
        assert_eq!(path(&h, cx), None);
    }
}

mod extensions {
    use super::*;

    #[gpui::test]
    fn receive_resized_after_init_and_on_change(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, card(Vec::new()));
        let resized = |class| Event::Resized(class);
        assert_eq!(
            h.started,
            [resized(SizeClass::Compact)],
            "sent when the card starts, queued behind init"
        );

        expand(&h, cx);
        assert_eq!(h.recorder.take(), [resized(SizeClass::Expanded)]);
        expand(&h, cx);
        assert!(
            h.recorder.take().is_empty(),
            "no event without a transition"
        );

        collapse(&h, cx);
        assert_eq!(h.recorder.take(), [resized(SizeClass::Compact)]);
        collapse(&h, cx);
        assert!(h.recorder.take().is_empty());
    }
}
