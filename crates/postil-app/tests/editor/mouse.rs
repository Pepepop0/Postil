//! Mouse clicks, drags, selection by keyboard and word motion.

use super::support::*;

#[gpui::test]
fn mouse_click_places_caret(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, MIXED);

    // Before a 2-byte char, before and after a 4-byte emoji, on the second line.
    for offset in [0, 1, 3, 7, 11, 12, 13, 15, 18, 19, 21, 25] {
        click_at(&editor, cx, offset, 1);
        assert_eq!(cursor(&editor, cx), offset, "click at offset {offset}");
        assert!(selection(&editor, cx).is_empty());
    }

    // Right of a line goes to its end; below the text goes to the end of the text.
    let row = at(&editor, cx, 3).y;
    let far = point(px(700.0), row);
    click(cx, far, 1);
    assert_eq!(cursor(&editor, cx), 18);
    click(cx, point(px(5.0), px(900.0)), 1);
    assert_eq!(cursor(&editor, cx), 25);

    // Shift+click extends from the caret; double click selects a word, triple the line.
    click_at(&editor, cx, 7, 1);
    let target = at(&editor, cx, 21);
    mouse_down(cx, target, 1, Modifiers::shift());
    mouse_up(cx, target);
    assert_eq!(selection(&editor, cx), 7..21);
    click_at(&editor, cx, 13, 2);
    assert_eq!(selection(&editor, cx), 12..18);
    click_at(&editor, cx, 7, 2);
    assert_eq!(selection(&editor, cx), 7..11, "the emoji is its own run");
    click_at(&editor, cx, 13, 3);
    assert_eq!(selection(&editor, cx), 0..18);
}

fn shift_arrows_keep_the_anchor(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Shift+arrows move the caret and keep the anchor (1).
    cx.simulate_keystrokes("shift-left");
    assert_eq!((selection(editor, cx), cursor(editor, cx)), (1..20, 20));
    cx.simulate_keystrokes("shift-home");
    assert_eq!((selection(editor, cx), cursor(editor, cx)), (1..19, 19));
    cx.simulate_keystrokes("shift-up");
    assert_eq!((selection(editor, cx), cursor(editor, cx)), (0..1, 0));
    cx.simulate_keystrokes("shift-end");
    assert_eq!(selection(editor, cx), 1..18);
    select(editor, cx, 1..1);
    cx.simulate_keystrokes("ctrl-shift-right");
    assert_eq!(selection(editor, cx), 1..6, "word right stops after héllo");
    cx.simulate_keystrokes("ctrl-shift-left");
    assert_eq!(
        selection(editor, cx),
        0..1,
        "the word start, past the anchor"
    );
}

fn ctrl_arrows_move_by_word(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Ctrl+Left/Right move by word over accents and emoji; Home/End stay on the line.
    select(editor, cx, 0..0);
    cx.simulate_keystrokes("ctrl-right ctrl-right");
    assert_eq!(cursor(editor, cx), 18);
    cx.simulate_keystrokes("ctrl-left");
    assert_eq!(cursor(editor, cx), 12);
    cx.simulate_keystrokes("end home");
    assert_eq!(cursor(editor, cx), 0);
}

fn plain_arrows_collapse_selection(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Plain arrows collapse a selection to its edge.
    select(editor, cx, 7..13);
    cx.simulate_keystrokes("left");
    assert_eq!((selection(editor, cx), cursor(editor, cx)), (7..7, 7));
    select(editor, cx, 7..13);
    cx.simulate_keystrokes("right");
    assert_eq!(cursor(editor, cx), 13);
}

fn typing_and_deleting_replace_selection(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Ctrl+A selects everything; typing replaces it; backspace and delete remove a selection.
    cx.simulate_keystrokes("ctrl-a");
    assert_eq!(selection(editor, cx), 0..25);
    cx.simulate_keystrokes("x->ñ");
    assert_eq!((text(editor, cx), cursor(editor, cx)), ("ñ".to_string(), 2));
    cx.simulate_keystrokes("a b ctrl-a backspace");
    assert_eq!(text(editor, cx), "");
    cx.simulate_keystrokes("a x->😀 b shift-left shift-left delete");
    assert_eq!(text(editor, cx), "a");
}

#[gpui::test]
fn mouse_drag_and_shift_arrows_select(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, MIXED);

    let start = at(&editor, cx, 1);
    mouse_down(cx, start, 1, Modifiers::none());
    for (offset, expected) in [(12, 1..12), (21, 1..21)] {
        let target = at(&editor, cx, offset);
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::none());
        assert_eq!(selection(&editor, cx), expected);
    }
    let release = at(&editor, cx, 21);
    mouse_up(cx, release);
    let elsewhere = at(&editor, cx, 3);
    cx.simulate_mouse_move(elsewhere, MouseButton::Left, Modifiers::none());
    assert_eq!(
        selection(&editor, cx),
        1..21,
        "a released drag no longer selects"
    );
    shift_arrows_keep_the_anchor(&editor, cx);
    ctrl_arrows_move_by_word(&editor, cx);
    plain_arrows_collapse_selection(&editor, cx);
    typing_and_deleting_replace_selection(&editor, cx);
}

#[test]
fn word_helpers_handle_accents_emoji_and_line_edges() {
    let text = "héllo 😀 wörld\nx";
    assert_eq!(word_right(text, 0), 6);
    assert_eq!(
        word_right(text, 6),
        18,
        "symbols and spaces are skipped to the next word"
    );
    assert_eq!(
        word_right(text, 18),
        19,
        "a line end steps over the newline"
    );
    assert_eq!(word_left(text, 18), 12);
    assert_eq!(word_left(text, 19), 18);
    assert_eq!(word_range(text, 13), 12..18);
    assert_eq!(
        word_range(text, 6),
        0..6,
        "at a word end the word wins over the space"
    );
    assert_eq!(word_range("", 0), 0..0);
}
