//! App state kept in files next to `layout.toml`: which extensions are active
//! (`extensions.toml`), the app preferences (`app.toml`) and the presets shipped with the app.

mod active;
mod plan;
mod prefs;
mod presets;
mod store;

pub use active::{ActiveExtensions, load_active, save_active};
pub use plan::{Plan, plan, valid_id};
pub use prefs::{AppPrefs, load_prefs, save_prefs};
pub use presets::{Preset, presets};
pub use store::{Loaded, load_toml, save_toml};
