//! Reading and writing the TOML state files: a corrupt file is kept as `<name>.bak`, writes are atomic.

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

/// A value plus the message to show the user when the file had to be discarded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded<T> {
    pub value: T,
    pub warning: Option<String>,
}

/// A missing file gives the default; a corrupt one is moved to `<name>.bak` and the default is
/// returned with a warning carrying the parse error. Err only when the file cannot be read or moved.
pub fn load_toml<T: DeserializeOwned + Default>(
    path: &Path,
    what: &str,
) -> Result<Loaded<T>, String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Loaded::default()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    let parse_error = match toml::from_str(&text) {
        Ok(value) => {
            return Ok(Loaded {
                value,
                warning: None,
            });
        }
        Err(e) => e,
    };
    let mut backup = OsString::from(path.as_os_str());
    backup.push(".bak");
    fs::rename(path, &backup)
        .map_err(|e| format!("cannot move corrupt {}: {e}", path.display()))?;
    Ok(Loaded {
        value: T::default(),
        warning: Some(format!(
            "{} is invalid and was moved to {}; using the default {what}.\n{parse_error}",
            path.display(),
            Path::new(&backup).display()
        )),
    })
}

/// Atomic: temp file + rename.
pub fn save_toml<T: Serialize>(path: &Path, value: &T, what: &str) -> Result<(), String> {
    let text = toml::to_string_pretty(value).map_err(|e| format!("cannot encode {what}: {e}"))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    let mut temp = OsString::from(path.as_os_str());
    temp.push(".tmp");
    fs::write(&temp, text).map_err(|e| format!("cannot write {temp:?}: {e}"))?;
    fs::rename(&temp, path).map_err(|e| format!("cannot replace {}: {e}", path.display()))
}
