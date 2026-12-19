//! `autofocus` focuses an input when it appears and whenever it flips from false to true.
//! Wrapped in `mod render` so the test paths are `render::...` as the acceptance list names them.

mod common;

mod render {
    use gpui::{Focusable, TestAppContext, VisualTestContext};
    use postil_host::{Card, Component, InputSpec, InputStyle};

    use crate::common::*;

    fn search(autofocus: bool) -> Card {
        card(vec![Component::Input(InputSpec {
            id: "q".to_string(),
            value: String::new(),
            placeholder: String::new(),
            style: InputStyle::Search,
            autofocus,
        })])
    }

    fn focused(h: &Harness, cx: &mut VisualTestContext) -> bool {
        let editor = h
            .hub
            .read_with(cx, |hub, _| hub.cards[0].widgets.inputs[&0].editor.clone());
        let handle = editor.read_with(cx, |editor, cx| editor.focus_handle(cx));
        cx.update(|window, _| handle.is_focused(window))
    }

    #[gpui::test]
    fn autofocus_flip_focuses_input(cx: &mut TestAppContext) {
        let (h, cx) = open(cx, search(false));
        assert!(!focused(&h, cx), "a new input without autofocus stays out");

        apply(&h, cx, search(true));
        assert!(focused(&h, cx), "false to true focuses the input");

        // Focus moves elsewhere; a card that keeps `true` must not take it back.
        cx.update(|window, cx| window.blur(cx));
        assert!(!focused(&h, cx));
        apply(&h, cx, search(true));
        assert!(!focused(&h, cx), "only the flip focuses");

        apply(&h, cx, search(false));
        apply(&h, cx, search(true));
        assert!(focused(&h, cx), "a second flip focuses again");
    }
}
