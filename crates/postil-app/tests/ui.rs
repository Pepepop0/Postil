//! Inputs, card shortcuts and the UI font.
//! Wrapped in `mod render` so the test paths are `render::...` as the acceptance list names them.

mod common;

mod render {
    use gpui::{Modifiers, TestAppContext, VisualContext, px};
    use postil_host::{
        Button, ColorStyle, Component, Event, Field, InputSpec, InputStyle, ItemsSpec, Shortcut,
    };

    use crate::common::*;

    #[gpui::test]
    fn input_emits_changed_and_submitted(cx: &mut TestAppContext) {
        let spec = InputSpec {
            id: "q".to_string(),
            value: String::new(),
            placeholder: "Search".to_string(),
            style: InputStyle::Search,
            autofocus: true,
        };
        let (h, cx) = open(cx, card(vec![Component::Input(spec.clone())]));
        let editor = h
            .hub
            .read_with(cx, |hub, _| hub.cards[0].widgets.inputs[&0].editor.clone());
        assert!(editor.read_with(cx, |e, _| e.text().is_empty()));

        cx.simulate_keystrokes("a b");
        let field = |value: &str| Field {
            name: "q".to_string(),
            value: value.to_string(),
        };
        assert_eq!(
            h.recorder.take(),
            [
                Event::InputChanged(field("a")),
                Event::InputChanged(field("ab"))
            ],
            "every change is sent at once, without the document debounce"
        );
        cx.simulate_keystrokes("enter");
        assert_eq!(h.recorder.take(), [Event::InputSubmitted(field("ab"))]);

        // A late echo of what the host already sent must not touch the text.
        apply(&h, cx, input_card(&spec, "a"));
        assert_eq!(editor.read_with(cx, |e, _| e.text().to_string()), "ab");

        // A value the extension chose itself replaces the text, without echoing an event.
        apply(&h, cx, input_card(&spec, "other"));
        assert_eq!(editor.read_with(cx, |e, _| e.text().to_string()), "other");
        assert!(h.recorder.take().is_empty());
    }

    fn input_card(spec: &InputSpec, value: &str) -> postil_host::Card {
        let spec = InputSpec {
            value: value.to_string(),
            ..spec.clone()
        };
        card(vec![Component::Input(spec)])
    }

    #[gpui::test]
    fn card_shortcuts_emit_actions(cx: &mut TestAppContext) {
        let mut shortcuts = card(vec![Component::Items(ItemsSpec {
            items: vec![item("a")],
            reorderable: false,
            color_style: ColorStyle::Bar,
        })]);
        shortcuts.shortcuts = vec![
            Shortcut {
                keys: "ctrl+n".into(),
                action: "new".into(),
            },
            Shortcut {
                keys: "escape".into(),
                action: "back".into(),
            },
            Shortcut {
                keys: "alt+up".into(),
                action: "up".into(),
            },
            Shortcut {
                keys: "delete".into(),
                action: "trash".into(),
            },
        ];
        let (h, cx) = open(cx, shortcuts);
        let action = |name: &str| Event::Action(name.to_string());

        // Without focus on the card nothing fires.
        cx.simulate_keystrokes("ctrl-n");
        assert!(h.recorder.take().is_empty());

        // Clicking the card focuses it; then the shortcuts fire, exact modifiers only.
        let _ = find_by_click(&h, cx, clicked("a"));
        cx.simulate_keystrokes("ctrl-n escape alt-up delete");
        assert_eq!(
            h.recorder.take(),
            [action("new"), action("back"), action("up"), action("trash")]
        );
        cx.simulate_keystrokes("ctrl-shift-n alt-down n");
        assert!(h.recorder.take().is_empty());
    }

    #[gpui::test]
    fn focused_text_widgets_keep_their_keys_from_card_shortcuts(cx: &mut TestAppContext) {
        let input = InputSpec {
            id: "q".to_string(),
            value: String::new(),
            placeholder: String::new(),
            style: InputStyle::Normal,
            autofocus: true,
        };
        let mut with_input = card(vec![Component::Input(input)]);
        let shortcut = |keys: &str, action: &str| Shortcut {
            keys: keys.into(),
            action: action.into(),
        };
        with_input.shortcuts = vec![
            shortcut("delete", "trash"),
            shortcut("ctrl+n", "new"),
            shortcut("escape", "back"),
            shortcut("alt+down", "down"),
        ];
        let (h, cx) = open(cx, with_input);

        cx.simulate_keystrokes("a delete backspace left right");
        let fired = h.recorder.actions();
        assert!(
            fired.is_empty(),
            "the field consumed its own keys: {fired:?}"
        );

        cx.simulate_keystrokes("ctrl-n escape alt-down");
        assert_eq!(h.recorder.actions(), ["new", "back", "down"]);
    }

    fn list_view() -> postil_host::Card {
        let search = InputSpec {
            id: "q".to_string(),
            value: String::new(),
            placeholder: String::new(),
            style: InputStyle::Search,
            autofocus: true,
        };
        let mut list = card(vec![Component::Input(search)]);
        list.shortcuts = vec![shortcut("escape", "back")];
        list
    }

    fn detail_view() -> postil_host::Card {
        let doc = postil_host::MarkdownDoc {
            source: "text".to_string(),
            editable: true,
            toggle_action: Some("toggle".to_string()),
            images: false,
        };
        let mut detail = card(vec![Component::Markdown(doc)]);
        detail.shortcuts = vec![shortcut("escape", "back"), shortcut("alt+up", "previous")];
        detail
    }

    fn shortcut(keys: &str, action: &str) -> Shortcut {
        Shortcut {
            keys: keys.into(),
            action: action.into(),
        }
    }

    #[gpui::test]
    fn card_keeps_shortcuts_after_the_focused_widget_is_replaced(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, list_view());
        cx.simulate_keystrokes("a");
        h.recorder.take();

        // The list gives way to a detail view: the search field, which had focus, is gone.
        apply(&h, cx, detail_view());
        cx.simulate_keystrokes("escape");
        assert_eq!(
            h.recorder.actions(),
            ["back"],
            "Escape works without a click"
        );
        cx.simulate_keystrokes("alt-up");
        assert_eq!(h.recorder.actions(), ["previous"]);

        // Ctrl+E reaches the extension through the document's toggle action.
        cx.simulate_keystrokes("ctrl-e");
        assert_eq!(h.recorder.actions(), ["toggle"]);
    }

    #[gpui::test]
    fn an_update_does_not_steal_focus_from_another_place(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, detail_view());
        // Nothing in the card had focus (no click): a later update must not grab it.
        apply(&h, cx, detail_view());
        cx.simulate_keystrokes("escape");
        assert!(h.recorder.actions().is_empty());
    }

    /// A card with a chip above an editable document; Escape and Alt+Down are shortcuts.
    fn editing_card() -> postil_host::Card {
        let doc = postil_host::MarkdownDoc {
            source: String::new(),
            editable: true,
            toggle_action: None,
            images: false,
        };
        let chip = Button {
            label: "A chip with a long enough label".to_string(),
            ..button("chip")
        };
        let chips = vec![chip];
        let mut editing = card(vec![Component::Buttons(chips), Component::Markdown(doc)]);
        editing.shortcuts = vec![shortcut("escape", "back"), shortcut("alt+down", "next")];
        editing
    }

    /// Types "hi" in the document, runs `trigger` at once, and checks that the extension got
    /// the text strictly before the action.
    fn assert_text_precedes(trigger: &str, action: &str, cx: &mut TestAppContext) {
        let (h, cx) = open(cx, editing_card());
        let chip = find_by_click(&h, cx, |events| {
            events
                .iter()
                .any(|e| matches!(e, Event::Action(a) if a == "chip"))
        });
        let editor = h
            .hub
            .read_with(cx, |hub, _| hub.cards[0].widgets.documents[&1].clone());
        cx.focus(&editor);
        cx.simulate_keystrokes("h i");
        assert!(
            h.recorder.take().is_empty(),
            "the debounce has not fired yet"
        );

        match trigger {
            "chip" => cx.simulate_click(chip, Modifiers::none()),
            keys => cx.simulate_keystrokes(keys),
        }

        let text = Event::TextChanged("hi".to_string());
        assert_eq!(h.recorder.take(), [text, Event::Action(action.to_string())]);
    }

    #[gpui::test]
    fn escape_shortcut_sends_pending_text_first(cx: &mut TestAppContext) {
        assert_text_precedes("escape", "back", cx);
    }

    #[gpui::test]
    fn alt_down_shortcut_sends_pending_text_first(cx: &mut TestAppContext) {
        assert_text_precedes("alt-down", "next", cx);
    }

    #[gpui::test]
    fn chip_click_sends_pending_text_first(cx: &mut TestAppContext) {
        assert_text_precedes("chip", "chip", cx);
    }

    fn width(
        cx: &gpui::App,
        family: &gpui::SharedString,
        weight: gpui::FontWeight,
        text: &str,
    ) -> f32 {
        let font = gpui::Font {
            weight,
            ..gpui::font(family.clone())
        };
        let system = cx.text_system();
        let face = system.resolve_font(&font);
        let advances = text.chars().map(|ch| system.advance(face, px(16.0), ch));
        advances
            .map(|advance| f32::from(advance.expect("glyph advance").width))
            .sum()
    }

    /// Shapes with gpui's real Linux text system (the test platform's is a no-op).
    #[test]
    fn bold_weight_changes_glyph_widths() {
        let (send, receive) = std::sync::mpsc::channel();
        // The headless event loop does not return after `quit`, so it runs on a thread that
        // outlives the test and reports through a channel.
        std::thread::spawn(move || {
            gpui::Application::headless().run(move |cx| {
                let family = postil_app::theme::font_family(cx);
                let sample = "Heading Typography";
                let regular = width(cx, &family, gpui::FontWeight::NORMAL, sample);
                let bold = width(cx, &family, gpui::FontWeight::BOLD, sample);
                // The receiver is gone only when the test already failed.
                let _ = send.send((family.to_string(), regular, bold));
                cx.quit();
            });
        });
        let timeout = std::time::Duration::from_secs(60);
        let (family, regular, bold) = receive.recv_timeout(timeout).expect("the app measured");

        assert_ne!(
            family, ".SystemUIFont",
            "no installed family with real bold faces"
        );
        assert!(
            bold > regular + 1.0,
            "{family}: regular {regular}, bold {bold}"
        );
    }
}
