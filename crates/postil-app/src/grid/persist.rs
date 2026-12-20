//! `layout.toml` persistence.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Rect;
use crate::state::{load_toml, save_toml};

const WHAT: &str = "layout";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    #[serde(default)]
    pub card: Vec<Placement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub id: String,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// The extension is inactive: the slot is only remembered for when it comes back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

impl Placement {
    pub fn new(id: &str, rect: Rect) -> Self {
        Self {
            id: id.to_string(),
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
            hidden: false,
        }
    }

    /// A remembered slot of an inactive extension.
    pub fn hidden(id: &str, rect: Rect) -> Self {
        Self {
            hidden: true,
            ..Self::new(id, rect)
        }
    }

    pub fn rect(&self) -> Rect {
        Rect {
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
        }
    }
}

/// A layout plus the message to show the user when the file had to be discarded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadedLayout {
    pub layout: Layout,
    pub notice: Option<String>,
}

/// A missing file gives the default; a corrupt one is moved to `<name>.bak` and the default is
/// returned with a notice carrying the parse error. Err only when the file cannot be read or moved.
pub fn load_layout(path: &Path) -> Result<LoadedLayout, String> {
    let loaded = load_toml(path, WHAT)?;
    Ok(LoadedLayout {
        layout: loaded.value,
        notice: loaded.warning,
    })
}

/// Atomic: temp file + rename.
pub fn save_layout(path: &Path, layout: &Layout) -> Result<(), String> {
    save_toml(path, layout, WHAT)
}
