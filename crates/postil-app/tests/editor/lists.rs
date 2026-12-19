//! Enter continuing lists, Ctrl+Enter checkboxes.

use super::support::*;

fn numbered_checkbox_and_quote_lists_continue(
    editor: &Entity<TextEditor>,
    cx: &mut VisualTestContext,
) {
    // Numbered lists count up, checkboxes start unchecked, quotes continue.
    for (start, after) in [
        ("1. um é", "1. um é\n2. "),
        ("9) nove", "9) nove\n10) "),
        ("- [x] feito 😀", "- [x] feito 😀\n- [ ] "),
        ("> citação é", "> citação é\n> "),
        ("  recuo", "  recuo\n  "),
        ("* estrela", "* estrela\n* "),
    ] {
        editor.update(cx, |e, cx| e.replace_text(start, cx));
        cx.simulate_keystrokes("enter");
        assert_eq!(text(editor, cx), after);
    }
}

fn enter_splits_an_item(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Enter in the middle of an item splits it and keeps the marker on the new line.
    editor.update(cx, |e, cx| {
        e.replace_text("- ab é cd", cx);
        e.select(6..6, cx);
    });
    cx.simulate_keystrokes("enter");
    assert_eq!(
        (text(editor, cx), cursor(editor, cx)),
        ("- ab \n- é cd".to_string(), 8)
    );
}

fn enter_on_an_empty_quote_leaves_it(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Enter on an empty quote line leaves the quote.
    editor.update(cx, |e, cx| e.replace_text("> a\n> ", cx));
    cx.simulate_keystrokes("enter");
    assert_eq!(text(editor, cx), "> a\n");
}

fn ctrl_enter_toggles_checkboxes(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Ctrl+Enter toggles the checkbox of the caret line and adds one to other lines.
    editor.update(cx, |e, cx| {
        e.replace_text("- [ ] ação 😀\nplain é\n- item\n1. n", cx)
    });
    editor.update(cx, |e, cx| e.select(4..4, cx));
    cx.simulate_keystrokes("ctrl-enter");
    assert_eq!(text(editor, cx).lines().next(), Some("- [x] ação 😀"));
    assert_eq!(cursor(editor, cx), 4);
    cx.simulate_keystrokes("ctrl-enter");
    assert_eq!(text(editor, cx).lines().next(), Some("- [ ] ação 😀"));
    for (needle, expected) in [
        ("plain é", "- [ ] plain é"),
        ("- item", "- [ ] item"),
        ("1. n", "1. [ ] n"),
    ] {
        let offset = text(editor, cx).find(needle).expect("line present") + 2;
        editor.update(cx, |e, cx| e.select(offset..offset, cx));
        cx.simulate_keystrokes("ctrl-enter");
        assert!(
            text(editor, cx).lines().any(|line| line == expected),
            "{expected}"
        );
    }
    // The whole toggle is one undo step.
    cx.simulate_keystrokes("ctrl-z");
    assert!(!text(editor, cx).contains("1. [ ] n"));
}

#[gpui::test]
fn enter_continues_lists_and_ctrl_enter_toggles_checkbox(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "- item é");

    // Bullets continue; Enter on the empty item removes it and leaves the list.
    cx.simulate_keystrokes("enter");
    assert_eq!(text(&editor, cx), "- item é\n- ");
    cx.simulate_keystrokes("x->ñ enter");
    assert_eq!(text(&editor, cx), "- item é\n- ñ\n- ");
    cx.simulate_keystrokes("enter");
    assert_eq!(
        (text(&editor, cx), cursor(&editor, cx)),
        ("- item é\n- ñ\n".to_string(), 15)
    );
    cx.simulate_keystrokes("enter");
    assert_eq!(
        text(&editor, cx),
        "- item é\n- ñ\n\n",
        "outside a list Enter is a newline"
    );
    numbered_checkbox_and_quote_lists_continue(&editor, cx);
    enter_splits_an_item(&editor, cx);
    enter_on_an_empty_quote_leaves_it(&editor, cx);
    ctrl_enter_toggles_checkboxes(&editor, cx);
}

#[gpui::test]
fn tab_and_shift_tab_indent_list_items(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "- a\n- b\n1. c\ntexto");

    // The caret line only; the caret keeps its place in the content.
    select(&editor, cx, 3..3);
    cx.simulate_keystrokes("tab");
    assert_eq!(
        (text(&editor, cx), cursor(&editor, cx)),
        ("  - a\n- b\n1. c\ntexto".to_string(), 5)
    );
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(text(&editor, cx), "- a\n- b\n1. c\ntexto");
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(
        text(&editor, cx),
        "- a\n- b\n1. c\ntexto",
        "nothing to outdent"
    );

    // Every selected line moves, and the move is one undo step.
    select(&editor, cx, 2..11);
    cx.simulate_keystrokes("tab");
    assert_eq!(text(&editor, cx), "  - a\n  - b\n  1. c\ntexto");
    assert_eq!(selection(&editor, cx), 4..17);
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(text(&editor, cx), "- a\n- b\n1. c\ntexto");
    cx.simulate_keystrokes("tab ctrl-z");
    assert_eq!(text(&editor, cx), "- a\n- b\n1. c\ntexto");

    // Quotes indent too; plain text keeps the old Tab (two spaces at the caret).
    editor.update(cx, |e, cx| e.replace_text("> q\ntexto", cx));
    select(&editor, cx, 0..0);
    cx.simulate_keystrokes("tab");
    assert_eq!(text(&editor, cx), "  > q\ntexto");
    select(&editor, cx, 11..11);
    cx.simulate_keystrokes("tab");
    assert_eq!(text(&editor, cx), "  > q\ntexto  ");

    // In a table Tab still moves between cells and edits nothing.
    editor.update(cx, |e, cx| {
        e.replace_text("| a | b |\n| - | - |\n| c | d |", cx)
    });
    select(&editor, cx, 2..2);
    cx.simulate_keystrokes("tab");
    assert_eq!(
        text(&editor, cx),
        "| a   | b   |\n| --- | --- |\n| c   | d   |",
        "the table is only aligned"
    );
    assert_ne!(cursor(&editor, cx), 2);
}

#[gpui::test]
fn selection_end_at_an_untouched_line_start_stays_there(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "- a\n- b\n- c\n- d");
    select(&editor, cx, 0..0);
    cx.simulate_keystrokes("shift-down shift-down shift-down");
    assert_eq!(selection(&editor, cx), 0..12);
    cx.simulate_keystrokes("tab");
    assert_eq!(selection(&editor, cx), 2..18);
    cx.simulate_keystrokes("tab");
    assert_eq!(text(&editor, cx), "    - a\n    - b\n    - c\n- d");
    assert_eq!(selection(&editor, cx), 4..24);
}
