//! What the chrome asks of the platform window, behind a trait so tests can record it.

use gpui::{ResizeEdge, Window};

pub trait WindowActions {
    /// Hands the pointer to the compositor to move the window.
    fn start_move(&self, window: &mut Window);
    fn start_resize(&self, window: &mut Window, edge: ResizeEdge);
    fn minimize(&self, window: &mut Window);
    /// Maximizes, or restores a window that is already maximized.
    fn toggle_maximize(&self, window: &mut Window);
    fn close(&self, window: &mut Window);
}

/// The real platform window.
pub struct SystemWindow;

impl WindowActions for SystemWindow {
    fn start_move(&self, window: &mut Window) {
        window.start_window_move();
    }

    fn start_resize(&self, window: &mut Window, edge: ResizeEdge) {
        window.start_window_resize(edge);
    }

    fn minimize(&self, window: &mut Window) {
        window.minimize_window();
    }

    fn toggle_maximize(&self, window: &mut Window) {
        window.zoom_window();
    }

    fn close(&self, window: &mut Window) {
        window.remove_window();
    }
}
