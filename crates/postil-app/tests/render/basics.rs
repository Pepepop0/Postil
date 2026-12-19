//! The plain text editor, links and accents.

use super::support::*;

#[gpui::test]
fn note_editor_handles_typing_backspace_arrows_paste(cx: &mut TestAppContext) {
    let (editor, cx) = editor_window(cx, EditorMode::MultiLine);
    cx.focus(&editor);

    // Typing, including a 2-byte and a 4-byte char.
    cx.simulate_keystrokes("h e->é l l o x->😀");
    assert_eq!(state(&editor, cx), ("héllo😀".to_string(), 10));

    // Backspace removes the whole emoji, then a char in the middle after two lefts.
    cx.simulate_keystrokes("backspace left left backspace");
    assert_eq!(state(&editor, cx), ("hélo".to_string(), 3));

    // Left over the 2-byte char lands on its boundary; at the start further moves and backspace are no-ops.
    cx.simulate_keystrokes("left left left backspace");
    assert_eq!(state(&editor, cx), ("hélo".to_string(), 0));

    // Right steps over é as one char; at the end right and delete are no-ops.
    cx.simulate_keystrokes("right right");
    assert_eq!(state(&editor, cx).1, 3);
    cx.simulate_keystrokes("end right delete");
    assert_eq!(state(&editor, cx), ("hélo".to_string(), 5));

    // Backspace at the end removes the last char.
    cx.simulate_keystrokes("backspace");
    assert_eq!(state(&editor, cx), ("hél".to_string(), 4));

    // Newline plus paste of multi-line text at the cursor (CRLF normalised).
    cx.simulate_keystrokes("enter");
    cx.write_to_clipboard(ClipboardItem::new_string("ü\r\nz😀".to_string()));
    cx.simulate_keystrokes("ctrl-v");
    assert_eq!(state(&editor, cx), ("hél\nü\nz😀".to_string(), 13));

    // Up keeps the column (1 char into "z😀" -> after "ü"), down returns to it.
    cx.simulate_keystrokes("left up");
    assert_eq!(state(&editor, cx).1, 7);
    cx.simulate_keystrokes("down");
    assert_eq!(state(&editor, cx).1, 9);
}

#[gpui::test]
fn editor_reports_changes_after_debounce_and_on_blur(cx: &mut TestAppContext) {
    let (editor, cx) = editor_window(cx, EditorMode::MultiLine);
    let events = collect_events(&editor, cx);
    cx.focus(&editor);

    cx.simulate_keystrokes("a");
    cx.executor()
        .advance_clock(DEBOUNCE - Duration::from_millis(10));
    cx.simulate_keystrokes("b");
    cx.executor()
        .advance_clock(DEBOUNCE - Duration::from_millis(10));
    assert!(
        changed(&events).is_empty(),
        "debounce restarts on every edit"
    );

    cx.executor().advance_clock(Duration::from_millis(10));
    assert_eq!(changed(&events), ["ab"]);

    cx.simulate_keystrokes("c");
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    assert_eq!(changed(&events), ["ab", "abc"]);

    // Every edit is also reported at once.
    let edited: Vec<EditorEvent> = events
        .borrow()
        .iter()
        .filter(|e| matches!(e, EditorEvent::Edited(_)))
        .cloned()
        .collect();
    assert_eq!(
        edited,
        [
            EditorEvent::Edited("a".into()),
            EditorEvent::Edited("ab".into()),
            EditorEvent::Edited("abc".into())
        ]
    );
}

#[gpui::test]
fn single_line_editor_ignores_enter_and_flattens_paste(cx: &mut TestAppContext) {
    let (editor, cx) = editor_window(cx, EditorMode::SingleLine);
    cx.focus(&editor);
    cx.write_to_clipboard(ClipboardItem::new_string("a\nb".to_string()));

    cx.simulate_keystrokes("x enter ctrl-v up");

    assert_eq!(state(&editor, cx), ("xa b".to_string(), 4));
}

#[test]
fn text_buffer_vertical_moves_keep_preferred_column() {
    let mut buffer = TextBuffer::new("abcdef\nÿ\nabcdef");
    buffer.move_by(Motion::Up);
    buffer.move_by(Motion::Up);
    // Cursor was at column 6 of the last line; the short middle line cannot hold it.
    buffer.move_by(Motion::Down);
    buffer.move_by(Motion::Down);
    assert_eq!(buffer.cursor(), buffer.text().len());

    let mut buffer = TextBuffer::new("abcdef\nÿ\nabcdef");
    buffer.move_by(Motion::Up);
    assert_eq!(buffer.cursor(), "abcdef\nÿ".len());
    buffer.move_by(Motion::Up);
    assert_eq!(buffer.cursor(), "abcdef".len());
}

#[test]
fn only_http_and_https_links_are_openable() {
    assert!(openable("https://example.com/a?b=1").is_some());
    assert!(openable("http://example.com").is_some());
    for bad in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "ftp://x.org",
        "mailto:a@b.c",
        "/relative",
        "",
    ] {
        assert!(openable(bad).is_none(), "{bad}");
    }
}

#[test]
fn card_accent_is_stable_and_spreads_over_the_palette() {
    use std::collections::HashSet;

    use postil_app::theme::card_accent;

    assert_eq!(card_accent("alpha-card"), card_accent("alpha-card"));
    let colors: HashSet<String> = (0..64)
        .map(|i| format!("{:?}", card_accent(&format!("ext-{i}"))))
        .collect();
    assert!(colors.len() >= 6, "only {} distinct accents", colors.len());
}
