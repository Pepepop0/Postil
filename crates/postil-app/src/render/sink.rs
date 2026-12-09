//! Where card events go: the extension's worker, or a recorder in tests; and the UI-state
//! requests rows make to whoever owns the window.

use gpui::{App, Pixels, Point};
use postil_host::{Command, DropPosition, Worker};

pub trait CommandSink {
    fn send(&self, command: Command);
}

impl CommandSink for Worker {
    fn send(&self, command: Command) {
        Worker::send(self, command)
    }
}

/// A right click on item `item` of component `component`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuRequest {
    pub component: usize,
    pub item: usize,
    pub position: Point<Pixels>,
}

/// Where a dragged row would land: relative to the item or button `target`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropHint {
    pub target: String,
    pub position: DropPosition,
}

/// UI state that lives above the card: the context menu and the drop indicator.
pub trait CardUi {
    fn open_menu(&self, request: MenuRequest, cx: &mut App);
    fn set_drop_hint(&self, hint: DropHint, cx: &mut App);
    /// The position last hinted for `target`, consumed by the drop that follows.
    fn take_drop_hint(&self, target: &str, cx: &mut App) -> Option<DropPosition>;
}
