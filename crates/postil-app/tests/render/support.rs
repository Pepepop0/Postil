//! Shared helpers: editor windows, event logs and a fake files port.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub use gpui::{
    ClipboardItem, Entity, Image, ImageFormat, TestAppContext, VisualContext, VisualTestContext,
};
pub use postil_app::render::editor::{Motion, Step, align_table, table_enter, table_tab};
pub use postil_app::render::images::{AssetReader, Lookup, is_safe_path};
pub use postil_app::render::markdown::{Align, Block, TextKind, parse};
pub use postil_app::render::{
    DEBOUNCE, EditorEvent, EditorInit, EditorLook, EditorMode, ImageStore, TextBuffer, TextEditor,
    openable,
};
pub use std::time::Duration;

pub fn editor_window(
    cx: &mut TestAppContext,
    mode: EditorMode,
) -> (Entity<TextEditor>, &mut VisualTestContext) {
    let (editor, cx) = cx.add_window_view(|window, cx| {
        TextEditor::new(
            EditorInit {
                text: "",
                mode,
                ..EditorInit::default()
            },
            window,
            cx,
        )
    });
    // Focus-change listeners (blur) only fire while the window is active.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (editor, cx)
}

pub fn collect_events(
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

pub fn state(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) -> (String, usize) {
    editor.read_with(cx, |e, _| (e.text().to_string(), e.cursor()))
}

pub fn changed(events: &Rc<RefCell<Vec<EditorEvent>>>) -> Vec<String> {
    events
        .borrow()
        .iter()
        .filter_map(|event| match event {
            EditorEvent::Changed(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

pub fn texts(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .map(|block| match block {
            Block::Text(t) => t.text.clone(),
            Block::Code(code) => format!("code:{code}"),
            Block::Rule => "rule".to_string(),
            Block::Image { alt, path } => format!("image:{alt}:{path}"),
            Block::Table(table) => format!("table:{}x{}", table.aligns.len(), table.rows.len()),
        })
        .collect()
}

pub fn applied(text: &str, edit: &postil_app::render::editor::Edit) -> String {
    let mut out = text.to_string();
    out.replace_range(edit.range.clone(), &edit.insert);
    out
}

pub struct FakeReader {
    pub files: HashMap<String, Vec<u8>>,
    pub reads: RefCell<Vec<String>>,
}

impl AssetReader for FakeReader {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        self.reads.borrow_mut().push(path.to_string());
        Ok(self.files.get(path).cloned())
    }
}

pub fn fake_store(files: &[(&str, &[u8])]) -> (ImageStore, Rc<FakeReader>) {
    let reader = Rc::new(FakeReader {
        files: files
            .iter()
            .map(|(path, data)| (path.to_string(), data.to_vec()))
            .collect(),
        reads: RefCell::default(),
    });
    (ImageStore::new(reader.clone()), reader)
}

pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\nfake";

pub fn image_window<'a>(
    cx: &'a mut TestAppContext,
    store: Option<ImageStore>,
    text: &str,
) -> (Entity<TextEditor>, &'a mut VisualTestContext) {
    let (editor, cx) = cx.add_window_view(|window, cx| {
        let init = EditorInit {
            text,
            mode: EditorMode::MultiLine,
            look: EditorLook::Document,
            images: store,
            ..EditorInit::default()
        };
        TextEditor::new(init, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.focus(&editor);
    cx.run_until_parked();
    (editor, cx)
}
