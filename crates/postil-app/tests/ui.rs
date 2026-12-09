//! Inputs, card shortcuts and the UI font.
//! Wrapped in `mod render` so the test paths are `render::...` as the acceptance list names them.

mod common;

mod render {
    use gpui::{TestAppContext, px};
    use postil_host::{Component, Event, Field, InputSpec, InputStyle, ItemsSpec, Shortcut};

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
