//! GPUI view over `TextBuffer`: state, focus, edits and the debounced change events.

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Bounds, Context, EventEmitter, FocusHandle, Focusable, Pixels, Point, Subscription, Task,
    Window,
};
use postil_host::Asset;

use super::buffer::TextBuffer;
use super::layout::Shared;
use super::menu::EditorMenu;
use super::style::StyleCache;
use crate::render::images::ImageStore;

/// Quiet time after the last edit before `EditorEvent::Changed` is emitted.
pub const DEBOUNCE: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EditorMode {
    #[default]
    SingleLine,
    MultiLine,
}

/// How the editor looks: a Markdown document with toolbar and live styling, or a plain field.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EditorLook {
    Document,
    #[default]
    Field,
    Title,
    Search,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EditorEvent {
    /// The full text, sent 500 ms after the last edit and immediately when focus is lost.
    Changed(String),
    /// The full text after every edit.
    Edited(String),
    /// Enter in a single-line editor.
    Submitted(String),
    /// Ctrl+E in a document with a toggle action.
    Action(String),
    /// An image was pasted: its path in the text and its bytes.
    AssetPasted(Asset),
}

#[derive(Default)]
pub struct EditorInit<'a> {
    pub text: &'a str,
    pub mode: EditorMode,
    /// Faint text drawn while the editor is empty.
    pub placeholder: &'a str,
    pub look: EditorLook,
    pub toggle_action: Option<String>,
    /// Images are drawn and can be pasted only with a store.
    pub images: Option<ImageStore>,
}

pub struct TextEditor {
    pub(super) focus: FocusHandle,
    pub(super) buffer: TextBuffer,
    pub(super) mode: EditorMode,
    pub(super) look: EditorLook,
    pub(super) placeholder: String,
    pub(super) toggle_action: Option<String>,
    pub(super) images: Option<ImageStore>,
    pub(super) shared: Rc<Shared>,
    /// Line styles of the current text; `None` when stale.
    pub(super) styles: Option<StyleCache>,
    pub(super) dragging: bool,
    pub(super) menu: Option<EditorMenu>,
    /// Edits not yet reported through `EditorEvent::Changed`.
    dirty: bool,
    debounce: Option<Task<()>>,
    _blur: Subscription,
}

impl EventEmitter<EditorEvent> for TextEditor {}

impl Focusable for TextEditor {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextEditor {
    pub fn new(init: EditorInit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        let blur = cx.on_blur(&focus, window, |editor, _, cx| {
            editor.debounce = None;
            editor.flush(cx);
            cx.notify();
        });
        Self {
            focus,
            buffer: TextBuffer::new(init.text),
            mode: init.mode,
            look: init.look,
            placeholder: init.placeholder.to_string(),
            toggle_action: init.toggle_action,
            images: init.images,
            shared: Rc::default(),
            styles: None,
            dragging: false,
            menu: None,
            dirty: false,
            debounce: None,
            _blur: blur,
        }
    }

    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    pub fn cursor(&self) -> usize {
        self.buffer.cursor()
    }

    pub fn selection(&self) -> std::ops::Range<usize> {
        self.buffer.selection()
    }

    pub fn selected_text(&self) -> &str {
        self.buffer.selected_text()
    }

    /// Selects `range` (the caret ends at its end) and scrolls it into view.
    pub fn select(&mut self, range: std::ops::Range<usize>, cx: &mut Context<Self>) {
        self.navigate(cx, |buffer| buffer.select_range(range));
    }

    /// The text of a line as painted by the last frame: markers hidden or shown.
    pub fn painted_text(&self, line: usize) -> Option<String> {
        self.shared
            .hits
            .borrow()
            .get(line)
            .map(|hit| hit.layout.text())
    }

    /// Scroll position of the text (zero or negative).
    pub fn scroll_offset(&self) -> Point<Pixels> {
        self.shared.scroll.offset()
    }

    /// Bounds of the scrolling viewport as painted by the last frame.
    pub fn viewport(&self) -> Bounds<Pixels> {
        self.shared.scroll.bounds()
    }

    /// The caret rectangle in window coordinates, once the text has been painted.
    pub fn caret_bounds(&self) -> Option<Bounds<Pixels>> {
        self.shared.caret_bounds(self.buffer.cursor())
    }

    /// Where the char at a source offset was painted, in window coordinates.
    pub fn position_of(&self, offset: usize) -> Option<Bounds<Pixels>> {
        self.shared.caret_bounds(offset)
    }

    /// Updates what the surrounding card says about the document.
    pub fn set_document_options(
        &mut self,
        toggle_action: Option<String>,
        images: Option<ImageStore>,
    ) {
        self.toggle_action = toggle_action;
        self.images = images;
    }

    /// The host sent text. Unsent edits always win; otherwise a different text replaces ours
    /// (caret clamped, undo history dropped).
    pub fn sync_external(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.dirty || self.buffer.text() == text {
            return;
        }
        self.buffer.set_text(text);
        self.styles = None;
        self.menu = None;
        cx.notify();
    }

    /// Unconditional replacement for host-owned values: caret at the end, no event.
    pub fn replace_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.buffer.reset(text);
        self.styles = None;
        self.menu = None;
        self.dirty = false;
        self.debounce = None;
        cx.notify();
    }

    fn flush(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.take_unsent() {
            cx.emit(EditorEvent::Changed(text));
        }
    }

    /// The full text when edits were not reported yet, marking them as reported. For callers
    /// that are about to drop the editor and so cannot rely on `EditorEvent` delivery.
    pub fn take_unsent(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.dirty) {
            return None;
        }
        self.debounce = None;
        Some(self.buffer.text().to_string())
    }

    fn schedule_flush(&mut self, cx: &mut Context<Self>) {
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            // An Err means the editor was dropped meanwhile: nothing left to report.
            let _ = this.update(cx, |editor, cx| editor.flush(cx));
        }));
    }

    /// Runs a buffer change; when it changed the text, reports and redraws.
    pub(super) fn edit(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut TextBuffer) -> bool,
    ) {
        self.buffer.set_clock(cx.background_executor().now());
        if !change(&mut self.buffer) {
            return;
        }
        self.dirty = true;
        self.styles = None;
        self.menu = None;
        self.shared.reveal.set(true);
        self.schedule_flush(cx);
        cx.emit(EditorEvent::Edited(self.buffer.text().to_string()));
        cx.notify();
    }

    /// Runs a caret or selection change.
    pub(super) fn navigate(
        &mut self,
        cx: &mut Context<Self>,
        motion: impl FnOnce(&mut TextBuffer),
    ) {
        motion(&mut self.buffer);
        self.shared.reveal.set(true);
        cx.notify();
    }

    pub(super) fn is_document(&self) -> bool {
        self.look == EditorLook::Document
    }

    /// The styles of every line, computed once per text change.
    pub(super) fn line_styles(&mut self) -> &StyleCache {
        let text = self.buffer.text();
        self.styles.get_or_insert_with(|| StyleCache::new(text))
    }

    /// How many line projections were computed since the text last changed.
    pub fn projections_built(&self) -> usize {
        self.styles
            .as_ref()
            .map_or(0, StyleCache::projections_built)
    }
}
