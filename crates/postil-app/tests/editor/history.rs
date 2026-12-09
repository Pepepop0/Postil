//! Undo and redo grouping.

use super::support::*;

fn typed(buffer: &mut TextBuffer, start: Instant, after: Duration, value: &str) {
    buffer.set_clock(start + after);
    buffer.insert(value);
}

#[test]
fn undo_groups_follow_pauses_and_newlines() {
    let start = Instant::now();
    let mut buffer = TextBuffer::new("");
    for (step, ch) in ["a", "é", "😀"].iter().enumerate() {
        typed(
            &mut buffer,
            start,
            Duration::from_millis(100 * step as u64),
            ch,
        );
    }
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "", "quick typing is one step");
    assert!(buffer.redo());
    assert_eq!((buffer.text(), buffer.cursor()), ("aé😀", 7));

    // A pause longer than the limit starts a new step.
    typed(&mut buffer, start, GROUP_PAUSE * 3, "z");
    buffer.undo();
    assert_eq!(buffer.text(), "aé😀");

    // Newline is its own step and the typing after it starts another.
    for value in ["x", "\n", "y"] {
        typed(&mut buffer, start, GROUP_PAUSE * 4, value);
    }
    for expected in ["aé😀x\n", "aé😀x", "aé😀"] {
        buffer.undo();
        assert_eq!(buffer.text(), expected);
    }
}

#[test]
fn undo_groups_break_on_caret_jumps_and_kind_switches() {
    let start = Instant::now();
    let mut buffer = TextBuffer::new("aé😀");
    typed(&mut buffer, start, Duration::ZERO, "1");
    buffer.move_by(Motion::Left);
    buffer.move_by(Motion::Right);
    typed(&mut buffer, start, Duration::ZERO, "2");
    buffer.backspace();
    buffer.backspace();
    for expected in ["aé😀12", "aé😀1", "aé😀"] {
        buffer.undo();
        assert_eq!(buffer.text(), expected);
    }
}

#[test]
fn a_new_edit_drops_the_redo_stack_and_undo_restores_the_selection() {
    let mut buffer = TextBuffer::new("aé😀");
    buffer.insert("n");
    buffer.undo();
    buffer.insert("m");
    assert!(!buffer.redo());
    buffer.select_all();
    buffer.insert("w");
    assert_eq!(buffer.text(), "w");
    buffer.undo();
    assert_eq!(buffer.text(), "aé😀m");
    assert_eq!(buffer.selection(), 0..buffer.text().len());
}

#[gpui::test]
fn undo_redo_groups_typing(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "");

    cx.simulate_keystrokes("a b x->é");
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(text(&editor, cx), "", "one step for quick typing");
    cx.simulate_keystrokes("ctrl-shift-z");
    assert_eq!(
        (text(&editor, cx), cursor(&editor, cx)),
        ("abé".to_string(), 4)
    );
    cx.simulate_keystrokes("ctrl-z ctrl-y");
    assert_eq!(text(&editor, cx), "abé");

    // The clock the editor uses is the executor's: a pause splits the step.
    cx.executor()
        .advance_clock(GROUP_PAUSE + Duration::from_millis(50));
    cx.simulate_keystrokes("x->😀 x->😀");
    cx.simulate_keystrokes("enter c");
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(text(&editor, cx), "abé😀😀\n");
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(text(&editor, cx), "abé😀😀");
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(text(&editor, cx), "abé");
    cx.simulate_keystrokes("ctrl-z ctrl-z");
    assert_eq!(text(&editor, cx), "");
    cx.simulate_keystrokes("ctrl-y ctrl-y ctrl-y");
    assert_eq!(text(&editor, cx), "abé😀😀\n");

    // Undo also reports the change to the host.
    let log = events(&editor, cx);
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(*log.borrow(), [EditorEvent::Edited("abé😀😀".into())]);
}
