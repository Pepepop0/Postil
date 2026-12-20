//! The Settings dialog driven through its entities. The extension page tests run the real
//! `fixture` extension (compiled to wasm by the host's test helpers) with a fake keyring.

#[path = "../fakes/mod.rs"]
mod fakes;
mod settings_ui;
mod support;
