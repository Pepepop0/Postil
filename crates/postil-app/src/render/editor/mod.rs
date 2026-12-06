//! Hand-written text editor: buffer model plus the GPUI view (no IME, no selection).

mod buffer;
mod view;

pub use buffer::TextBuffer;
pub use view::{DEBOUNCE, EditorEvent, EditorInit, EditorMode, TextEditor};
