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

#[gpui::test]
fn shortcut_strike_code_and_headings(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "um é dois");
    select(&editor, cx, 3..5);
    for (keys, expected) in [
        ("ctrl-shift-x", "um ~~é~~ dois"),
        ("ctrl-shift-x", "um é dois"),
        ("ctrl-shift-c", "um `é` dois"),
        ("ctrl-shift-c", "um é dois"),
    ] {
        cx.simulate_keystrokes(keys);
        assert_eq!(text(&editor, cx), expected, "{keys}");
    }

    // Ctrl+N sets the heading level of the line; the same level again removes it.
    select(&editor, cx, 3..3);
    for (keys, expected) in [
        ("ctrl-1", "# um é dois"),
        ("ctrl-1", "um é dois"),
        ("ctrl-2", "## um é dois"),
        ("ctrl-3", "### um é dois"),
        ("ctrl-3", "um é dois"),
    ] {
        cx.simulate_keystrokes(keys);
        assert_eq!(text(&editor, cx), expected, "{keys}");
    }

    // Every selected line takes the level of the first one; one undo step undoes it all.
    editor.update(cx, |e, cx| e.replace_text("a\n# b\nc", cx));
    select(&editor, cx, 0..7);
    cx.simulate_keystrokes("ctrl-2");
    assert_eq!(text(&editor, cx), "## a\n## b\n## c");
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(text(&editor, cx), "a\n# b\nc");

    // Plain Ctrl+C and Ctrl+X keep copying and cutting.
    select(&editor, cx, 0..1);
    cx.simulate_keystrokes("ctrl-x");
    assert_eq!(text(&editor, cx), "\n# b\nc");
}
