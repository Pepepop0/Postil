//! `app.toml`: the preferences of the app. Keys this version does not know are kept.

use std::path::Path;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::store::{Loaded, load_toml, save_toml};
use crate::theme::Density;

const WHAT: &str = "preferences";
const COMFORTABLE: &str = "confortavel";
const COMPACT: &str = "compacta";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppPrefs {
    #[serde(with = "density_name", default)]
    pub density: Density,
    #[serde(default = "enabled")]
    pub notifications: bool,
    /// Ids of the extensions whose side panel the user folded away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sidebar_collapsed: Vec<String>,
    #[serde(flatten)]
    pub other: toml::Table,
}

fn enabled() -> bool {
    true
}

impl Default for AppPrefs {
    fn default() -> Self {
        Self {
            density: Density::default(),
            notifications: true,
            sidebar_collapsed: Vec::new(),
            other: toml::Table::new(),
        }
    }
}

mod density_name {
    use super::*;

    pub fn serialize<S: Serializer>(density: &Density, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_str(match density {
            Density::Comfortable => COMFORTABLE,
            Density::Compact => COMPACT,
        })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<Density, D::Error> {
        let name = String::deserialize(input)?;
        match name.as_str() {
            COMFORTABLE => Ok(Density::Comfortable),
            COMPACT => Ok(Density::Compact),
            _ => Err(serde::de::Error::custom(format!(
                "density must be '{COMFORTABLE}' or '{COMPACT}', not '{name}'"
            ))),
        }
    }
}

pub fn load_prefs(file: &Path) -> Result<Loaded<AppPrefs>, String> {
    load_toml(file, WHAT)
}

pub fn save_prefs(file: &Path, prefs: &AppPrefs) -> Result<(), String> {
    save_toml(file, prefs, WHAT)
}
