//! Scrolling and keeping the caret visible.

use super::support::*;

fn scroll_y(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) -> Pixels {
    editor.read_with(cx, |e, _| e.scroll_offset().y)
}

fn viewport(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    editor.read_with(cx, |e, _| e.viewport())
}

/// The caret is painted and inside the viewport.
fn assert_caret_visible(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    let caret = editor
        .read_with(cx, |e, _| e.caret_bounds())
        .expect("caret painted");
    let view = viewport(editor, cx);
    assert!(caret.top() >= view.top(), "{caret:?} above {view:?}");
    assert!(
        caret.bottom() <= view.bottom() + px(1.0),
        "{caret:?} below {view:?}"
    );
}

fn moving_up_scrolls_back(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    for _ in 0..60 {
        cx.simulate_keystrokes("up");
        settle(cx);
    }
    assert_caret_visible(editor, cx);
    cx.simulate_keystrokes("ctrl-home");
    settle(cx);
    assert_eq!(scroll_y(editor, cx), px(0.0));
}

fn wheel_scrolls_without_moving_the_caret(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    let centre = viewport(editor, cx).center();
    cx.simulate_event(ScrollEvent {
        position: centre,
        delta: ScrollDelta::Pixels(point(px(0.0), px(-60.0))),
        modifiers: Modifiers::none(),
        touch_phase: TouchPhase::Moved,
        source: ScrollSource::Pointer,
    });
    assert_eq!(scroll_y(editor, cx), px(-60.0));
    assert_eq!(cursor(editor, cx), 0);
    // Typing brings the caret back into view.
    cx.simulate_keystrokes("x");
    settle(cx);
    assert_eq!(scroll_y(editor, cx), px(0.0));
}

#[gpui::test]
fn scrolls_to_keep_caret_visible(cx: &mut TestAppContext) {
    let body = (0..100)
        .map(|i| format!("línea {i} 😀"))
        .collect::<Vec<_>>()
        .join("\n");
    let (editor, cx) = open_doc(cx, &body);
    cx.simulate_resize(size(px(420.0), px(170.0)));
    cx.run_until_parked();

    cx.simulate_keystrokes("ctrl-home");
    assert_eq!(scroll_y(&editor, cx), px(0.0));
    cx.simulate_keystrokes("ctrl-end");
    settle(cx);
    assert!(scroll_y(&editor, cx) < px(0.0), "scrolled down");
    assert_caret_visible(&editor, cx);
    moving_up_scrolls_back(&editor, cx);
    wheel_scrolls_without_moving_the_caret(&editor, cx);
}
