//! The canvas: the start guide, organize mode and the command palette.
//! Wrapped in `mod`s so the test paths are `organize::...`, `palette::...`, `empty_hub::...`.

mod empty_hub;
#[path = "../fakes/mod.rs"]
mod fakes;
mod organize;
mod palette;
mod support;
