//! Ctrl+E and the host text sync.

use super::support::*;

#[gpui::test]
fn ctrl_e_sends_toggle_action(cx: &mut TestAppContext) {
    let init = EditorInit {
        toggle_action: Some("toggle".into()),
        ..doc_init("nota é")
    };
    let (editor, cx) = open(cx, init);
    let log = events(&editor, cx);

    cx.simulate_keystrokes("ctrl-e");
    assert_eq!(*log.borrow(), [EditorEvent::Action("toggle".into())]);
    assert_eq!(text(&editor, cx), "nota é", "the key is not typed");

    // Without an action the document has no Ctrl+E.
    editor.update(cx, |e, _| e.set_document_options(None, None));
    cx.simulate_keystrokes("ctrl-e");
    assert_eq!(log.borrow().len(), 1);
    editor.update(cx, |e, _| {
        e.set_document_options(Some("other".into()), None)
    });
    cx.simulate_keystrokes("ctrl-e");
    assert_eq!(
        log.borrow().last(),
        Some(&EditorEvent::Action("other".into()))
    );
}

#[gpui::test]
fn unsent_edits_are_not_replaced_by_host_text(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "olá");
    let log = events(&editor, cx);
    let sync = |cx: &mut VisualTestContext, host: &str| {
        editor.update(cx, |e, cx| e.sync_external(host, cx));
    };

    // Unsent edits win, even though the host sent something else.
    cx.simulate_keystrokes("x->ç x->ã");
    sync(cx, "do host");
    assert_eq!(text(&editor, cx), "oláçã");

    // Once sent, a different host text replaces the editor's: caret clamped, undo cleared.
    cx.executor().advance_clock(DEBOUNCE);
    assert_eq!(
        log.borrow().last(),
        Some(&EditorEvent::Changed("oláçã".into()))
    );
    sync(cx, "oi");
    assert_eq!(
        (text(&editor, cx), cursor(&editor, cx)),
        ("oi".to_string(), 2)
    );
    cx.simulate_keystrokes("ctrl-z");
    assert_eq!(text(&editor, cx), "oi", "undo history is gone");

    // The same text changes nothing, not even the caret; the host text is never echoed back.
    select(&editor, cx, 1..1);
    sync(cx, "oi");
    assert_eq!(cursor(&editor, cx), 1);
    assert!(
        log.borrow()
            .iter()
            .all(|e| !matches!(e, EditorEvent::Changed(t) if t == "oi"))
    );

    // A shorter host text clamps a caret that no longer fits, on a char boundary.
    editor.update(cx, |e, cx| e.replace_text("aaé", cx));
    assert_eq!(cursor(&editor, cx), 4);
    sync(cx, "a😀");
    assert_eq!(cursor(&editor, cx), 1, "byte 4 is inside the emoji");
    select(&editor, cx, 5..5);
    sync(cx, "é");
    assert_eq!(cursor(&editor, cx), 2);
}
