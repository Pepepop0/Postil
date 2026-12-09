//! Formatting shortcuts and toolbar commands.

use super::support::*;

fn bold_and_italic_toggle_around_the_selection(
    editor: &Entity<TextEditor>,
    cx: &mut VisualTestContext,
) {
    select(editor, cx, 3..5);
    cx.simulate_keystrokes("ctrl-b");
    assert_eq!(text(editor, cx), "um **é** dois 😀");
    assert_eq!(
        selection(editor, cx),
        5..7,
        "the selection stays on the word"
    );
    cx.simulate_keystrokes("ctrl-b");
    assert_eq!(text(editor, cx), "um é dois 😀");
    assert_eq!(selection(editor, cx), 3..5);

    cx.simulate_keystrokes("ctrl-i");
    assert_eq!(text(editor, cx), "um *é* dois 😀");
    cx.simulate_keystrokes("ctrl-b");
    assert_eq!(
        text(editor, cx),
        "um ***é*** dois 😀",
        "bold over italic nests"
    );
    cx.simulate_keystrokes("ctrl-b ctrl-i");
    assert_eq!(text(editor, cx), "um é dois 😀");
}

fn emoji_wraps_whole_and_empty_selection_types_between(
    editor: &Entity<TextEditor>,
    cx: &mut VisualTestContext,
) {
    select(editor, cx, 11..15);
    cx.simulate_keystrokes("ctrl-b");
    assert_eq!(text(editor, cx), "um é dois **😀**");
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(
        text(editor, cx),
        "um é dois 😀",
        "formatting is one undo step"
    );

    select(editor, cx, 5..5);
    cx.simulate_keystrokes("ctrl-b");
    assert_eq!(
        (text(editor, cx), cursor(editor, cx)),
        ("um é**** dois 😀".to_string(), 7)
    );
    cx.simulate_keystrokes("x->ñ");
    assert_eq!(text(editor, cx), "um é**ñ** dois 😀");
    cx.simulate_keystrokes("ctrl-z ctrl-z");
}

#[gpui::test]
fn shortcuts_format_selection(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "um é dois 😀");
    bold_and_italic_toggle_around_the_selection(&editor, cx);
    emoji_wraps_whole_and_empty_selection_types_between(&editor, cx);

    // Ctrl+K builds a link: the caret goes where the address is typed.
    select(&editor, cx, 3..5);
    cx.simulate_keystrokes("ctrl-k");
    assert_eq!(
        (text(&editor, cx), cursor(&editor, cx)),
        ("um [é]() dois 😀".to_string(), 8)
    );
    cx.simulate_keystrokes("h t t p");
    assert_eq!(text(&editor, cx), "um [é](http) dois 😀");
}

#[gpui::test]
fn toolbar_formats_lines_wraps_code_and_inserts_a_table(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "um [é](http) dois 😀");
    let apply = |cx: &mut VisualTestContext, format: Format| {
        editor.update(cx, |e, cx| e.apply_format(format, cx));
    };

    editor.update(cx, |e, cx| e.select(0..0, cx));
    for (format, expected) in [
        (Format::Bullet, "- um [é](http) dois 😀"),
        (Format::Checkbox, "- [ ] um [é](http) dois 😀"),
        (Format::Checkbox, "um [é](http) dois 😀"),
        (Format::Quote, "> um [é](http) dois 😀"),
        (Format::Quote, "um [é](http) dois 😀"),
        (Format::Heading, "# um [é](http) dois 😀"),
        (Format::Heading, "## um [é](http) dois 😀"),
        (Format::Heading, "### um [é](http) dois 😀"),
        (Format::Heading, "#### um [é](http) dois 😀"),
        (Format::Heading, "um [é](http) dois 😀"),
    ] {
        apply(cx, format);
        assert_eq!(text(&editor, cx), expected);
    }
    editor.update(cx, |e, cx| e.select(3..4, cx));
    apply(cx, Format::Code);
    assert_eq!(text(&editor, cx), "um `[`é](http) dois 😀");

    // The table template goes below the caret line, its first header cell selected.
    editor.update(cx, |e, cx| e.replace_text("texto é", cx));
    apply(cx, Format::Table);
    assert_eq!(
        text(&editor, cx),
        "texto é\n\n| Coluna 1 | Coluna 2 |\n| -------- | -------- |\n|          |          |"
    );
    assert_eq!(
        editor.read_with(cx, |e, _| e.selected_text().to_string()),
        "Coluna 1"
    );
}

#[gpui::test]
fn plain_fields_have_no_formatting_shortcuts(cx: &mut TestAppContext) {
    let (field, cx) = open(
        cx,
        EditorInit {
            text: "ab",
            ..EditorInit::default()
        },
    );
    cx.simulate_keystrokes("ctrl-a ctrl-b ctrl-i ctrl-k");
    assert_eq!(text(&field, cx), "ab");
}
