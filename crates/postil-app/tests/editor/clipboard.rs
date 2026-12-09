//! Copy, cut and paste.

use super::support::*;

#[gpui::test]
fn copy_cut_paste_roundtrip(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, MIXED);

    click_at(&editor, cx, 13, 2);
    cx.simulate_keystrokes("ctrl-c");
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("wörld")
    );
    assert_eq!(text(&editor, cx), MIXED, "copy leaves the text alone");

    cx.simulate_keystrokes("ctrl-x");
    assert_eq!(text(&editor, cx), "héllo 😀 \nsecond");
    assert_eq!(cursor(&editor, cx), 12);
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("wörld")
    );

    cx.simulate_keystrokes("ctrl-v");
    assert_eq!(text(&editor, cx), MIXED);
    assert_eq!(cursor(&editor, cx), 18);

    // Pasting over a selection replaces it; the emoji survives the clipboard.
    select(&editor, cx, 7..11);
    cx.simulate_keystrokes("ctrl-x ctrl-v ctrl-v");
    assert_eq!(text(&editor, cx), "héllo 😀😀 wörld\nsecond");

    // Copy and cut without a selection do nothing; CRLF is normalised on paste.
    select(&editor, cx, 0..0);
    cx.write_to_clipboard(ClipboardItem::new_string("keep".to_string()));
    cx.simulate_keystrokes("ctrl-c ctrl-x");
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("keep")
    );
    cx.write_to_clipboard(ClipboardItem::new_string("é\r\nz😀".to_string()));
    cx.simulate_keystrokes("ctrl-v");
    assert!(text(&editor, cx).starts_with("é\nz😀héllo"));
}
