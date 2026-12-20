//! Key bindings that open the palette.

use gpui::{App, KeyBinding};

use crate::actions::OpenPalette;
use crate::render::editor::EDITOR_CONTEXT;
use crate::widgets::TEXT_FIELD_CONTEXT;

/// Ctrl+Shift+P opens it from anywhere, `/` only when no text input has the focus.
pub fn bind(cx: &mut App) {
    let outside_text = format!("!{TEXT_FIELD_CONTEXT} && !{EDITOR_CONTEXT}");
    cx.bind_keys([
        KeyBinding::new("ctrl-shift-p", OpenPalette, None),
        KeyBinding::new("/", OpenPalette, Some(outside_text.as_str())),
    ]);
}
