//! `extensions.toml`: the ids of the extensions the user activated.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::store::{Loaded, load_toml, save_toml};
use crate::grid::Layout;

const WHAT: &str = "extension list";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveExtensions {
    #[serde(default)]
    pub active: Vec<String>,
}

/// On the first run (no `extensions.toml`) the extensions that already have a card in the
/// layout become active, so an existing canvas survives the upgrade; otherwise none is.
pub fn load_active(file: &Path, layout: &Layout) -> Result<Loaded<ActiveExtensions>, String> {
    if file.exists() {
        return load_toml(file, WHAT);
    }
    let active: Vec<String> = layout
        .card
        .iter()
        .filter(|placement| !placement.hidden)
        .map(|placement| placement.id.clone())
        .collect();
    let value = ActiveExtensions { active };
    let warning = match value.active.is_empty() {
        true => None,
        false => save_active(file, &value).err(),
    };
    Ok(Loaded { value, warning })
}

pub fn save_active(file: &Path, active: &ActiveExtensions) -> Result<(), String> {
    save_toml(file, active, WHAT)
}
