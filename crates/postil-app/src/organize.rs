//! Organize mode: the pieces drawn over the canvas while cards are moved and resized.
//! The hub decides when and where; everything here is a pure view of the geometry it is given.

mod guides;
mod parts;
mod pill;

pub use guides::grid_guides;
pub use parts::{
    Inert, drag_icon, inert, previous_size_outline, resize_handle, size_hint, size_label,
    target_cells,
};
pub use pill::pill;
