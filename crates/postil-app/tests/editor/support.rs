//! Shared helpers: test windows, event logs and mouse positions.

use std::cell::RefCell;
use std::rc::Rc;

pub use gpui::{
    Bounds, ClipboardItem, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels,
    Point, ScrollDelta, ScrollEvent, ScrollSource, TestAppContext, TouchPhase, VisualContext,
    VisualTestContext, point, px, size,
};
pub use postil_app::render::editor::{
    Format, GROUP_PAUSE, LineKind, LineStyle, Look, Motion, Projection, style_document, word_left,
    word_range, word_right,
};
pub use postil_app::render::{
    DEBOUNCE, EditorEvent, EditorInit, EditorLook, EditorMode, TextBuffer, TextEditor,
};
pub use std::time::{Duration, Instant};

pub fn doc_init(text: &str) -> EditorInit<'_> {
    EditorInit {
        text,
        mode: EditorMode::MultiLine,
        look: EditorLook::Document,
        ..EditorInit::default()
    }
}
pub fn open<'a>(
    cx: &'a mut TestAppContext,
    init: EditorInit<'_>,
) -> (Entity<TextEditor>, &'a mut VisualTestContext) {
    let (editor, cx) = cx.add_window_view(|window, cx| TextEditor::new(init, window, cx));
    // Focus-change listeners (blur) only fire while the window is active.
    cx.update(|window, _| window.activate_window());
    cx.focus(&editor);
    cx.run_until_parked();
    (editor, cx)
}
pub fn open_doc<'a>(
    cx: &'a mut TestAppContext,
    text: &str,
) -> (Entity<TextEditor>, &'a mut VisualTestContext) {
    open(cx, doc_init(text))
}
pub fn events(
    editor: &Entity<TextEditor>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<EditorEvent>>> {
    let log = Rc::new(RefCell::new(Vec::new()));
    let sink = log.clone();
    cx.update(|_, app| {
        app.subscribe(editor, move |_, event: &EditorEvent, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach()
    });
    log
}
pub fn text(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) -> String {
    editor.read_with(cx, |e, _| e.text().to_string())
}
pub fn cursor(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) -> usize {
    editor.read_with(cx, |e, _| e.cursor())
}
pub fn selection(
    editor: &Entity<TextEditor>,
    cx: &mut VisualTestContext,
) -> std::ops::Range<usize> {
    editor.read_with(cx, |e, _| e.selection())
}
pub fn select(
    editor: &Entity<TextEditor>,
    cx: &mut VisualTestContext,
    range: std::ops::Range<usize>,
) {
    editor.update(cx, |e, cx| e.select(range, cx));
    cx.run_until_parked();
}

/// Window position just inside the char at `offset`.
pub fn at(editor: &Entity<TextEditor>, cx: &mut VisualTestContext, offset: usize) -> Point<Pixels> {
    let bounds = editor
        .read_with(cx, |e, _| e.position_of(offset))
        .expect("text was painted");
    point(
        bounds.origin.x + px(1.0),
        bounds.origin.y + bounds.size.height / 2.0,
    )
}
pub fn mouse_down(
    cx: &mut VisualTestContext,
    position: Point<Pixels>,
    clicks: usize,
    modifiers: Modifiers,
) {
    cx.simulate_event(MouseDownEvent {
        position,
        button: MouseButton::Left,
        modifiers,
        click_count: clicks,
        first_mouse: false,
    });
}
pub fn mouse_up(cx: &mut VisualTestContext, position: Point<Pixels>) {
    cx.simulate_event(MouseUpEvent {
        position,
        button: MouseButton::Left,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
}

/// Frames the window until a scroll that needs several of them has settled.
pub fn settle(cx: &mut VisualTestContext) {
    for _ in 0..8 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
}
pub fn click_at(
    editor: &Entity<TextEditor>,
    cx: &mut VisualTestContext,
    offset: usize,
    clicks: usize,
) {
    let position = at(editor, cx, offset);
    click(cx, position, clicks);
}
pub fn click(cx: &mut VisualTestContext, position: Point<Pixels>, clicks: usize) {
    mouse_down(cx, position, clicks, Modifiers::none());
    mouse_up(cx, position);
}
pub const MIXED: &str = "héllo 😀 wörld\nsecond";
