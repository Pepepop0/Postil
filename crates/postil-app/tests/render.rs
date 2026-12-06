use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{ClipboardItem, Entity, TestAppContext, VisualContext, VisualTestContext};
use postil_app::render::markdown::{Block, TextKind, parse};
use postil_app::render::{
    DEBOUNCE, EditorEvent, EditorInit, EditorMode, TextBuffer, TextEditor, openable,
};

fn editor_window(
    cx: &mut TestAppContext,
    mode: EditorMode,
) -> (Entity<TextEditor>, &mut VisualTestContext) {
    let (editor, cx) =
        cx.add_window_view(|window, cx| TextEditor::new(EditorInit { text: "", mode }, window, cx));
    // Focus-change listeners (blur) only fire while the window is active.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (editor, cx)
}

fn collect_events(
    editor: &Entity<TextEditor>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<EditorEvent>>> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    cx.update(|_, app| {
        app.subscribe(editor, move |_, event: &EditorEvent, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach()
    });
    events
}

fn state(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) -> (String, usize) {
    editor.read_with(cx, |e, _| (e.text().to_string(), e.cursor()))
}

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
        events.borrow().is_empty(),
        "debounce restarts on every edit"
    );

    cx.executor().advance_clock(Duration::from_millis(10));
    assert_eq!(*events.borrow(), [EditorEvent::Changed("ab".into())]);

    cx.simulate_keystrokes("c");
    cx.update(|window, _| window.blur());
    cx.run_until_parked();
    assert_eq!(
        events.borrow().last(),
        Some(&EditorEvent::Changed("abc".into()))
    );
    assert_eq!(events.borrow().len(), 2);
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
    buffer.move_up();
    buffer.move_up();
    // Cursor was at column 6 of the last line; the short middle line cannot hold it.
    buffer.move_down();
    buffer.move_down();
    assert_eq!(buffer.cursor(), buffer.text().len());

    let mut buffer = TextBuffer::new("abcdef\nÿ\nabcdef");
    buffer.move_up();
    assert_eq!(buffer.cursor(), "abcdef\nÿ".len());
    buffer.move_up();
    assert_eq!(buffer.cursor(), "abcdef".len());
}

#[test]
fn markdown_shows_raw_html_as_text() {
    let blocks = parse("<script>alert(1)</script>\n\nhello <b>bold</b> world");

    let texts: Vec<&str> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        texts,
        ["<script>alert(1)</script>", "hello <b>bold</b> world"]
    );
}

#[test]
fn markdown_builds_headings_lists_and_links() {
    let blocks = parse("# Title\n\n- one\n- **two** [x](https://e.com)\n\n1. first\n\n`c`");

    let Block::Text(heading) = &blocks[0] else {
        panic!("{blocks:?}")
    };
    assert_eq!(heading.kind, TextKind::Heading(1));
    let Block::Text(second) = &blocks[2] else {
        panic!("{blocks:?}")
    };
    assert_eq!(second.text, "two x");
    assert_eq!(second.spans[0].range, 0..3);
    assert!(second.spans[0].style.bold);
    assert_eq!(second.spans[1].link.as_deref(), Some("https://e.com"));
    let Block::Text(ordered) = &blocks[3] else {
        panic!("{blocks:?}")
    };
    assert_eq!(
        ordered.kind,
        TextKind::ListItem {
            depth: 0,
            marker: "1.".into()
        }
    );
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
fn markdown_marks_blockquote_paragraphs() {
    let blocks = parse("> quoted\n\nplain");

    let quotes: Vec<(bool, &str)> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some((t.quote, t.text.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(quotes, [(true, "quoted"), (false, "plain")]);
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
