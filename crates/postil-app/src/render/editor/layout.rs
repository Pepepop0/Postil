//! Where the lines of the editor were painted last frame: hit testing, caret position,
//! and scrolling the caret into view. Shared between the view and its paint callbacks.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{Bounds, Pixels, Point, ScrollHandle, TextLayout, Window, point, px, size};

use super::style::Projection;
use crate::theme;

/// A line laid out and painted by the last frame.
pub struct LineHit {
    /// Source offset of the line start and the line length in bytes.
    pub start: usize,
    pub len: usize,
    pub bounds: Bounds<Pixels>,
    pub layout: TextLayout,
    pub projection: Rc<Projection>,
}

#[derive(Default)]
pub struct Shared {
    pub hits: RefCell<Vec<LineHit>>,
    /// Scroll the caret into view on the next paint.
    pub reveal: Cell<bool>,
    pub scroll: ScrollHandle,
}

impl Shared {
    /// The source offset closest to a window position, clamped to the painted lines.
    pub fn hit_test(&self, position: Point<Pixels>) -> Option<usize> {
        let hits = self.hits.borrow();
        let hit = hits
            .iter()
            .find(|hit| position.y <= hit.bounds.bottom())
            .or(hits.last())?;
        let display = match hit.layout.index_for_position(position) {
            Ok(index) | Err(index) => index,
        };
        Some(hit.start + hit.projection.to_source(display).min(hit.len))
    }

    /// The source range of the line painted at a window position, without its line break.
    pub fn line_under(&self, position: Point<Pixels>) -> Option<std::ops::Range<usize>> {
        let hits = self.hits.borrow();
        let hit = hits.iter().find(|hit| hit.bounds.contains(&position))?;
        Some(hit.start..hit.start + hit.len)
    }

    /// The caret rectangle of a source offset, in window coordinates.
    pub fn caret_bounds(&self, offset: usize) -> Option<Bounds<Pixels>> {
        let hits = self.hits.borrow();
        let hit = hits
            .iter()
            .find(|hit| (hit.start..=hit.start + hit.len).contains(&offset))?;
        let display = hit.projection.to_display(offset - hit.start);
        let origin = hit.layout.position_for_index(display)?;
        Some(Bounds::new(
            origin,
            size(px(theme::CARET_WIDTH), hit.layout.line_height()),
        ))
    }

    /// Scrolls so that `caret` is inside the viewport.
    pub fn reveal_caret(&self, caret: Bounds<Pixels>, window: &mut Window) {
        let view = self.scroll.bounds();
        let margin = px(4.0);
        let mut offset = self.scroll.offset();
        if caret.top() < view.top() {
            offset.y += view.top() - caret.top() + margin;
        } else if caret.bottom() > view.bottom() {
            offset.y -= caret.bottom() - view.bottom() + margin;
        } else {
            return;
        }
        let floor = -self.scroll.max_offset().height;
        offset.y = offset.y.clamp(floor, px(0.0));
        if offset.y == self.scroll.offset().y {
            return;
        }
        self.scroll.set_offset(point(offset.x, offset.y));
        // The content may have grown since the last layout: check again next frame.
        self.reveal.set(true);
        window.refresh();
    }
}
