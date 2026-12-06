//! `layout.toml` persistence.

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::Rect;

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
}

impl Placement {
    pub fn new(id: &str, rect: Rect) -> Self {
        Self {
            id: id.to_string(),
            x: rect.x,
            y: rect.y,
            w: rect.w,
            h: rect.h,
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
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(LoadedLayout::default()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    let parse_error = match toml::from_str(&text) {
        Ok(layout) => {
            return Ok(LoadedLayout {
                layout,
                notice: None,
            });
        }
        Err(e) => e,
    };
    let mut backup = OsString::from(path.as_os_str());
    backup.push(".bak");
    fs::rename(path, &backup)
        .map_err(|e| format!("cannot move corrupt {}: {e}", path.display()))?;
    Ok(LoadedLayout {
        layout: Layout::default(),
        notice: Some(format!(
            "{} is invalid and was moved to {}; using the default layout.\n{parse_error}",
            path.display(),
            Path::new(&backup).display()
        )),
    })
}

/// Atomic: temp file + rename.
pub fn save_layout(path: &Path, layout: &Layout) -> Result<(), String> {
    let text = toml::to_string_pretty(layout).map_err(|e| format!("cannot encode layout: {e}"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let mut temp = OsString::from(path.as_os_str());
    temp.push(".tmp");
    fs::write(&temp, text).map_err(|e| format!("cannot write {:?}: {e}", temp))?;
    fs::rename(&temp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}
