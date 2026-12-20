//! Organize mode: moving and resizing cards on the grid. Always off at startup.

use gpui::{AnyElement, Context, IntoElement, KeyDownEvent, Window};

use super::hub::Hub;
use crate::grid::{DragKind, PixelRect, Rect, VIEW_ROWS};
use crate::organize::{
    grid_guides, pill, previous_size_outline, size_hint, size_label, target_cells,
};
use crate::theme;

impl Hub {
    pub fn organize_mode(&self) -> bool {
        self.organize
    }

    /// Turns the mode on or off. Turning it on brings an expanded card back to the grid; turning
    /// it off drops a drag in progress.
    pub fn set_organize_mode(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.organize == on {
            return;
        }
        self.organize = on;
        match on {
            true => self.collapse_card(cx),
            false => self.active_drag = None,
        }
        cx.notify();
    }

    /// A modal covers the canvas: keys belong to it.
    pub(super) fn modal_open(&self) -> bool {
        self.settings_open() || self.palette_open()
    }

    /// True while the card is being moved or resized.
    pub(super) fn dragging(&self, id: &str) -> bool {
        let active = self.active_drag.as_ref();
        active.is_some_and(|active| active.drag.id == id)
    }

    /// True while a drag of this card would end on an area another card holds.
    pub(super) fn drop_blocked(&self, id: &str) -> bool {
        let Some(active) = self.active_drag.as_ref().filter(|a| a.drag.id == id) else {
            return false;
        };
        active
            .proposal
            .is_some_and(|rect| !self.grid.is_free(id, &rect))
    }

    /// The `w × h` hint shown while a card is being resized.
    pub fn resize_hint(&self) -> Option<String> {
        let active = self.active_drag.as_ref()?;
        let proposal = active.proposal.as_ref()?;
        (active.drag.kind == DragKind::Resize).then(|| size_label(proposal))
    }

    /// Where the card being moved is drawn: its slot shifted by how far the pointer went.
    pub(super) fn floating_bounds(&self, id: &str) -> Option<PixelRect> {
        let active = self.active_drag.as_ref()?;
        if !self.moving(id) {
            return None;
        }
        let at = self.metrics.bounds(&self.grid.rect(id)?);
        Some(PixelRect {
            left: at.left + active.drag.dx,
            top: at.top + active.drag.dy,
            ..at
        })
    }

    /// Rows of the canvas: organize mode shows at least a screenful of grid.
    pub(super) fn canvas_rows(&self, rows: u32) -> u32 {
        match self.organize {
            true => rows.max(VIEW_ROWS),
            false => rows,
        }
    }

    /// Guide bands under the cards; none while the mode is off.
    pub(super) fn organize_guides(&self, rows: u32) -> Vec<AnyElement> {
        match self.organize {
            true => grid_guides(&self.metrics, rows),
            false => Vec::new(),
        }
    }

    /// What a drag in progress draws over the cards: the target cells of a move, or the previous
    /// size and the size hint of a resize.
    pub(super) fn drag_layers(&self) -> Vec<AnyElement> {
        let Some(active) = &self.active_drag else {
            return Vec::new();
        };
        let Some(proposal) = active.proposal else {
            return Vec::new();
        };
        match active.drag.kind {
            DragKind::Move => {
                let free = self.grid.is_free(&active.drag.id, &proposal);
                target_cells(&self.metrics, &proposal, drop_color(free))
            }
            DragKind::Resize => self.resize_layers(&active.drag.id, &proposal),
        }
    }

    fn resize_layers(&self, id: &str, proposal: &Rect) -> Vec<AnyElement> {
        let Some(before) = self.grid.rect(id) else {
            return Vec::new();
        };
        vec![
            previous_size_outline(self.metrics.bounds(&before)),
            size_hint(self.metrics.bounds(proposal), proposal),
        ]
    }

    /// The pill with `Concluir`, only while the mode is on.
    pub(super) fn organize_pill(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let done = cx.listener(|hub, _, _, cx| hub.set_organize_mode(false, cx));
        self.organize.then(|| pill(done).into_any_element())
    }
}

fn drop_color(free: bool) -> gpui::Rgba {
    match free {
        true => theme::accent(),
        false => theme::danger(),
    }
}

/// Runs before the focused element sees a key: Esc leaves the mode, and nothing else reaches
/// the inert cards. A modal on top keeps its keys.
pub(super) fn on_key_captured(
    hub: &mut Hub,
    event: &KeyDownEvent,
    _: &mut Window,
    cx: &mut Context<Hub>,
) {
    if !hub.organize || hub.modal_open() {
        return;
    }
    let keystroke = &event.keystroke;
    if keystroke.key == "escape" && !keystroke.modifiers.modified() {
        hub.set_organize_mode(false, cx);
    }
    cx.stop_propagation();
}
