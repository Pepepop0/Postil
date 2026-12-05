//! Converts pointer drags in pixels into snapped cell rectangles.

use super::{COLUMNS, Grid, MIN_H, MIN_W, Rect, Rejected};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragKind {
    Move,
    Resize,
}

/// A pointer drag of `dx`/`dy` pixels applied to the card `id`.
#[derive(Debug, Clone, PartialEq)]
pub struct Drag {
    pub id: String,
    pub kind: DragKind,
    pub dx: f32,
    pub dy: f32,
}

/// Pixel size of one cell and of the gap between cells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    pub col_width: f32,
    pub row_height: f32,
    pub gap: f32,
}

/// Pixel bounds of a card, relative to the grid origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PixelRect {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Metrics {
    /// Splits the available width into 12 columns separated by gaps.
    pub fn for_width(width: f32, row_height: f32, gap: f32) -> Metrics {
        let usable = width - gap * (COLUMNS - 1) as f32;
        Metrics {
            col_width: (usable / COLUMNS as f32).max(1.0),
            row_height,
            gap,
        }
    }

    pub fn bounds(&self, rect: &Rect) -> PixelRect {
        let span = |cells: u32, size: f32| cells as f32 * size + (cells - 1) as f32 * self.gap;
        PixelRect {
            left: rect.x as f32 * (self.col_width + self.gap),
            top: rect.y as f32 * (self.row_height + self.gap),
            width: span(rect.w, self.col_width),
            height: span(rect.h, self.row_height),
        }
    }

    fn cells(&self, dx: f32, dy: f32) -> (i64, i64) {
        let snap = |delta: f32, pitch: f32| (delta / pitch).round() as i64;
        (
            snap(dx, self.col_width + self.gap),
            snap(dy, self.row_height + self.gap),
        )
    }
}

impl Grid {
    /// Where `drag` would drop the card: snapped to cells and clamped to the columns,
    /// without checking collisions. `None` when the card is unknown.
    pub fn propose(&self, drag: &Drag, metrics: &Metrics) -> Option<Rect> {
        let from = self.rect(&drag.id)?;
        let (cx, cy) = metrics.cells(drag.dx, drag.dy);
        let moved = |value: u32, delta: i64, min: i64, max: i64| {
            (value as i64 + delta).clamp(min, max.max(min)) as u32
        };
        Some(match drag.kind {
            DragKind::Move => Rect {
                x: moved(from.x, cx, 0, (COLUMNS - from.w) as i64),
                y: moved(from.y, cy, 0, i64::MAX / 2),
                ..from
            },
            DragKind::Resize => Rect {
                w: moved(from.w, cx, MIN_W as i64, (COLUMNS - from.x) as i64),
                h: moved(from.h, cy, MIN_H as i64, i64::MAX / 2),
                ..from
            },
        })
    }

    /// Completes a drag. Rejected (card unchanged) when the proposed area is taken.
    pub fn apply_drag(&mut self, drag: &Drag, metrics: &Metrics) -> Result<Rect, Rejected> {
        let proposed = self.propose(drag, metrics).ok_or(Rejected)?;
        self.commit(&drag.id, proposed)
    }
}
