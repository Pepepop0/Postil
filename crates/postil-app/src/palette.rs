//! The command palette: a filtered list of actions and cards behind a text field.

mod filter;
mod keys;
mod view;

pub use filter::{Match, rank};
pub use keys::bind as bind_keys;
pub use view::{PaletteCommand, PaletteEvent, PaletteItem, PaletteView};
