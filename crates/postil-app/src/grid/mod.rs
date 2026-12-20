//! Pure layout model: a 12-column grid of cards measured in cells. No UI types here.

mod drag;
mod persist;

pub use drag::{Drag, DragKind, Metrics, PixelRect};
pub use persist::{Layout, LoadedLayout, Placement, load_layout, save_layout};

pub const COLUMNS: u32 = 12;
pub const DEFAULT_W: u32 = 4;
pub const DEFAULT_H: u32 = 7;
pub const MIN_W: u32 = 2;
pub const MIN_H: u32 = 2;
/// Bounds every row index so hand-edited layouts cannot overflow or stall the placement scan.
pub const MAX_ROWS: u32 = 1000;
/// Rows of the canvas that fit the window; a new card goes to a free spot within them, and
/// below the last card when there is none.
pub const VIEW_ROWS: u32 = 11;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.x.saturating_add(other.w)
            && other.x < self.x.saturating_add(self.w)
            && self.y < other.y.saturating_add(other.h)
            && other.y < self.y.saturating_add(self.h)
    }

    pub fn clamped(self) -> Rect {
        let w = self.w.clamp(MIN_W, COLUMNS);
        let h = self.h.clamp(MIN_H, MAX_ROWS);
        Rect {
            x: self.x.min(COLUMNS - w),
            y: self.y.min(MAX_ROWS - h),
            w,
            h,
        }
    }
}

/// The drop was refused because the target area is taken; the card keeps its position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rejected;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grid {
    cards: Vec<(String, Rect)>,
}

impl Grid {
    /// Builds a grid from a saved layout. Entries for ids not in `ids` are ignored,
    /// entries that no longer fit and ids without an entry go to the first free position.
    pub fn from_layout(layout: &Layout, ids: &[String]) -> Grid {
        let mut grid = Grid::default();
        for placement in &layout.card {
            let known = ids.contains(&placement.id);
            if placement.hidden || !known || grid.rect(&placement.id).is_some() {
                continue;
            }
            let rect = placement.rect().clamped();
            if grid.is_free(&placement.id, &rect) {
                grid.cards.push((placement.id.clone(), rect));
            }
        }
        for id in ids {
            grid.place(id);
        }
        grid
    }

    pub fn to_layout(&self) -> Layout {
        Layout {
            card: self
                .cards
                .iter()
                .map(|(id, rect)| Placement::new(id, *rect))
                .collect(),
        }
    }

    pub fn rect(&self, id: &str) -> Option<Rect> {
        self.cards.iter().find(|(c, _)| c == id).map(|(_, r)| *r)
    }

    /// Places `id` at the first free position (row-major scan) unless it already has one.
    /// `None` when the grid has no free spot within `MAX_ROWS`: the card is then not shown.
    pub fn place(&mut self, id: &str) -> Option<Rect> {
        if let Some(rect) = self.rect(id) {
            return Some(rect);
        }
        let rect = self.first_free(DEFAULT_W, DEFAULT_H)?;
        self.cards.push((id.to_string(), rect));
        Some(rect)
    }

    /// Puts a card of `w` by `h` cells (clamped to the grid) at the first free spot inside the
    /// first `VIEW_ROWS` rows; with none, on the first row below the last card. A card that
    /// already has a position keeps it.
    pub fn place_in_view(&mut self, id: &str, (w, h): (u32, u32)) -> Option<Rect> {
        if let Some(rect) = self.rect(id) {
            return Some(rect);
        }
        let size = Rect { x: 0, y: 0, w, h }.clamped();
        let in_view = self
            .first_free(size.w, size.h)
            .filter(|r| r.y + r.h <= VIEW_ROWS);
        let rect = in_view.unwrap_or(Rect {
            y: self.rows().min(MAX_ROWS - size.h),
            ..size
        });
        if !self.is_free(id, &rect) {
            return None;
        }
        self.cards.push((id.to_string(), rect));
        Some(rect)
    }

    /// Puts the card at exactly `rect` when that area is free.
    pub fn place_at(&mut self, id: &str, rect: Rect) -> Option<Rect> {
        let rect = rect.clamped();
        if self.rect(id).is_some() || !self.is_free(id, &rect) {
            return None;
        }
        self.cards.push((id.to_string(), rect));
        Some(rect)
    }

    /// Takes the card out and returns the area it had.
    pub fn remove(&mut self, id: &str) -> Option<Rect> {
        let ix = self.cards.iter().position(|(c, _)| c == id)?;
        Some(self.cards.remove(ix).1)
    }

    fn first_free(&self, w: u32, h: u32) -> Option<Rect> {
        (0..=MAX_ROWS - h)
            .flat_map(|y| (0..=COLUMNS - w).map(move |x| Rect { x, y, w, h }))
            .find(|candidate| self.is_free("", candidate))
    }

    pub fn is_free(&self, id: &str, rect: &Rect) -> bool {
        self.cards
            .iter()
            .all(|(other, r)| other == id || !r.overlaps(rect))
    }

    pub fn commit(&mut self, id: &str, rect: Rect) -> Result<Rect, Rejected> {
        let rect = rect.clamped();
        if !self.is_free(id, &rect) {
            return Err(Rejected);
        }
        let slot = self
            .cards
            .iter_mut()
            .find(|(c, _)| c == id)
            .ok_or(Rejected)?;
        slot.1 = rect;
        Ok(rect)
    }

    pub fn rows(&self) -> u32 {
        self.cards.iter().map(|(_, r)| r.y + r.h).max().unwrap_or(0)
    }
}
