//! The state of the active extensions: `extensions.toml`, the layout's hidden slots,
//! `app.toml` and the presets. No wasm: folders with a manifest only load as error cards.

#[path = "../fakes/mod.rs"]
mod fakes;
mod presets;
mod state;
