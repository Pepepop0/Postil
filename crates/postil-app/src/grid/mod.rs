//! Pure layout model: a 12-column grid of cards measured in cells. No UI types here.

mod drag;
mod persist;

pub use drag::{Drag, DragKind, Metrics, PixelRect};
pub use persist::{Layout, Placement, load_layout, save_layout};

pub const COLUMNS: u32 = 12;
pub const DEFAULT_W: u32 = 4;
pub const DEFAULT_H: u32 = 3;
pub const MIN_W: u32 = 2;
pub const MIN_H: u32 = 2;

/// A card position and size, in cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn overlaps(&self, other: &Rect) -> bool {
        self.x < other.x + other.w
            && other.x < self.x + self.w
            && self.y < other.y + other.h
            && other.y < self.y + self.h
    }

    /// Forces the size above the minimum and the whole card inside the columns.
    pub fn clamped(self) -> Rect {
        let w = self.w.clamp(MIN_W, COLUMNS);
        let h = self.h.max(MIN_H);
        Rect {
            x: self.x.min(COLUMNS - w),
            y: self.y,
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
            if !known || grid.rect(&placement.id).is_some() {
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
    pub fn place(&mut self, id: &str) -> Rect {
        if let Some(rect) = self.rect(id) {
            return rect;
        }
        let rect = self.first_free(DEFAULT_W, DEFAULT_H);
        self.cards.push((id.to_string(), rect));
        rect
    }

    fn first_free(&self, w: u32, h: u32) -> Rect {
        let bottom = self.cards.iter().map(|(_, r)| r.y + r.h).max().unwrap_or(0);
        for y in 0..=bottom {
            for x in 0..=COLUMNS - w {
                let candidate = Rect { x, y, w, h };
                if self.is_free("", &candidate) {
                    return candidate;
                }
            }
        }
        Rect {
            x: 0,
            y: bottom,
            w,
            h,
        }
    }

    /// True when `rect` overlaps no card other than `id` itself.
    pub fn is_free(&self, id: &str, rect: &Rect) -> bool {
        self.cards
            .iter()
            .all(|(other, r)| other == id || !r.overlaps(rect))
    }

    /// Moves `id` to `rect`, or leaves it untouched when the area is taken.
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

    /// Rows needed to show every card.
    pub fn rows(&self) -> u32 {
        self.cards.iter().map(|(_, r)| r.y + r.h).max().unwrap_or(0)
    }
}
