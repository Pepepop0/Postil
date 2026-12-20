//! Hand-written text editor. The buffer, history, formatting, tables and live styling are
//! pure modules; `view` and its siblings are the thin GPUI layer over them (no IME).

mod buffer;
mod commands;
mod edit;
mod format;
mod history;
mod inline;
mod keys;
mod layout;
mod line;
mod lines;
mod menu;
mod motion;
mod mouse;
mod paint;
mod prefix;
mod style;
mod table;
mod table_nav;
mod toolbar;
mod view;

/// The key context of every editor, for bindings that must not fire while typing.
pub const EDITOR_CONTEXT: &str = "TextEditor";

pub use buffer::{Motion, TextBuffer};
pub use commands::Format;
pub use edit::Edit;
pub use format::{LineFormat, enter, link, toggle_checkbox, toggle_lines, wrap};
pub use history::GROUP_PAUSE;
pub use lines::{cycle_heading, heading_level, set_heading, shift_indent};
pub use motion::{word_left, word_range, word_right};
pub use style::{
    LineKind, LineStyle, Look, Projection, StyleCache, StyleSpan, style_document, style_line,
};
pub use table::align as align_table;
pub use table_nav::{Step, enter as table_enter, in_table, insert_template, tab as table_tab};
pub use view::{DEBOUNCE, EditorEvent, EditorInit, EditorLook, EditorMode, TextEditor};
