//! The document editor: mouse, selection, clipboard, undo, scrolling, live styling,
//! formatting shortcuts and host sync. Pure logic is tested on the model; mouse and keys
//! run through GPUI test windows (whose text system is a fixed-advance stand-in).

mod clipboard;
mod format;
mod history;
mod lists;
mod mouse;
mod scroll;
mod style;
mod support;
mod sync;
