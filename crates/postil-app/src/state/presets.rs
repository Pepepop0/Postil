//! The presets of Settings › Extensions; the id lists are data (`assets/presets.toml`).

use serde::Deserialize;

const SOURCE: &str = include_str!("../../assets/presets.toml");

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Preset {
    pub id: String,
    pub label: String,
    /// Ids to activate; the ones that are not installed are skipped.
    pub extensions: Vec<String>,
}

#[derive(Deserialize)]
struct File {
    preset: Vec<Preset>,
}

/// The presets embedded in the app, in the order they are offered.
pub fn presets() -> Vec<Preset> {
    // The file ships inside the binary: a parse error is a build mistake, caught by the tests.
    toml::from_str::<File>(SOURCE)
        .expect("assets/presets.toml is valid")
        .preset
}
