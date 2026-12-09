//! The `files` capability: confined, atomic file access under one root folder.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;
const TEMP_SUFFIX: &str = ".postil-tmp";
const MAX_COMPONENT_BYTES: usize = 255;

pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub modified: u64,
    pub size: u64,
}

/// A root folder plus the rules that keep every operation inside it.
pub struct FileRoot {
    root: PathBuf,
}

impl FileRoot {
    /// Creates the folder when missing and resolves it (symlinks and all) once.
    pub fn new(path: &Path) -> Result<Self, String> {
        fs::create_dir_all(path).map_err(|e| format!("cannot create {}: {e}", path.display()))?;
        let root = path
            .canonicalize()
            .map_err(|e| format!("cannot resolve {}: {e}", path.display()))?;
        Ok(Self { root })
    }

    pub fn list(&self, dir: &str) -> Result<Vec<Entry>, String> {
        let path = self.resolve(dir)?;
        let entries = fs::read_dir(&path).map_err(|e| format!("cannot list '{dir}': {e}"))?;
        let mut out = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| format!("cannot list '{dir}': {e}"))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(TEMP_SUFFIX) {
                continue;
            }
            let meta = entry
                .metadata()
                .map_err(|e| format!("cannot stat '{name}': {e}"))?;
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            out.push(Entry {
                name,
                is_dir: meta.is_dir(),
                modified,
                size: meta.len(),
            });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(out)
    }

    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let full = self.resolve(path)?;
        let meta = match fs::metadata(&full) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("cannot read '{path}': {e}")),
        };
        if meta.len() > MAX_FILE_BYTES {
            return Err(format!("'{path}' is larger than 20 MiB"));
        }
        fs::read(&full)
            .map(Some)
            .map_err(|e| format!("cannot read '{path}': {e}"))
    }

    /// Temp file in the same folder, fsync, then rename over the target.
    pub fn write(&self, path: &str, data: &[u8]) -> Result<(), String> {
        if data.len() as u64 > MAX_FILE_BYTES {
            return Err("file is larger than 20 MiB".to_owned());
        }
        let full = self.resolve(path)?;
        let parent = full
            .parent()
            .ok_or_else(|| format!("invalid path '{path}'"))?;
        fs::create_dir_all(parent).map_err(|e| format!("cannot write '{path}': {e}"))?;
        self.ensure_inside(parent)?;
        let name = full
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let temp = parent.join(format!(".{name}{TEMP_SUFFIX}"));
        // Drop any leftover (a stale temp or a planted symlink) and create exclusively, so a
        // link can never redirect the write outside the root.
        if let Err(e) = fs::remove_file(&temp)
            && e.kind() != std::io::ErrorKind::NotFound
        {
            return Err(format!("cannot write '{path}': {e}"));
        }
        let write_temp = || -> std::io::Result<()> {
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            file.write_all(data)?;
            file.sync_all()?;
            fs::rename(&temp, &full)
        };
        write_temp().map_err(|e| {
            // Best effort: the temp file is already useless.
            let _ = fs::remove_file(&temp);
            format!("cannot write '{path}': {e}")
        })
    }

    pub fn delete(&self, path: &str) -> Result<(), String> {
        let full = self.resolve_non_root(path)?;
        let meta =
            fs::symlink_metadata(&full).map_err(|e| format!("cannot delete '{path}': {e}"))?;
        let result = if meta.is_dir() {
            fs::remove_dir(&full)
        } else {
            fs::remove_file(&full)
        };
        result.map_err(|e| format!("cannot delete '{path}': {e}"))
    }

    pub fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        let source = self.resolve_non_root(from)?;
        let target = self.resolve_non_root(to)?;
        if fs::symlink_metadata(&target).is_ok() {
            return Err(format!("'{to}' already exists"));
        }
        let parent = target
            .parent()
            .ok_or_else(|| format!("invalid path '{to}'"))?;
        fs::create_dir_all(parent).map_err(|e| format!("cannot rename '{from}': {e}"))?;
        self.ensure_inside(parent)?;
        fs::rename(&source, &target).map_err(|e| format!("cannot rename '{from}': {e}"))
    }

    pub fn mkdir(&self, path: &str) -> Result<(), String> {
        let full = self.resolve_non_root(path)?;
        fs::create_dir_all(&full).map_err(|e| format!("cannot create '{path}': {e}"))?;
        self.ensure_inside(&full)
    }

    fn resolve_non_root(&self, path: &str) -> Result<PathBuf, String> {
        if path.is_empty() {
            return Err("the root itself cannot be changed".to_owned());
        }
        self.resolve(path)
    }

    /// Lexical checks first, then a symlink check on the deepest existing ancestor.
    fn resolve(&self, path: &str) -> Result<PathBuf, String> {
        if path.is_empty() {
            return Ok(self.root.clone());
        }
        if path.starts_with('/') {
            return Err(format!("absolute path '{path}' is not allowed"));
        }
        let mut full = self.root.clone();
        for part in path.split('/') {
            check_component(part, path)?;
            full.push(part);
        }
        let existing = full.ancestors().find(|p| p.exists()).unwrap_or(&self.root);
        self.ensure_inside(existing)?;
        Ok(full)
    }

    fn ensure_inside(&self, path: &Path) -> Result<(), String> {
        let real = path
            .canonicalize()
            .map_err(|e| format!("cannot resolve path: {e}"))?;
        if real.starts_with(&self.root) {
            return Ok(());
        }
        Err("path escapes the files root".to_owned())
    }
}

fn check_component(part: &str, whole: &str) -> Result<(), String> {
    let bad = part.is_empty()
        || part == "."
        || part == ".."
        || part.len() > MAX_COMPONENT_BYTES
        || part.chars().any(|c| c.is_control() || c == '\\');
    if bad {
        return Err(format!("invalid path '{whole}'"));
    }
    Ok(())
}

/// Read-only handle for the UI (images). Same confinement as the guest sees.
#[derive(Clone)]
pub struct FileReader {
    root: std::sync::Arc<FileRoot>,
}

impl FileReader {
    pub(crate) fn new(root: std::sync::Arc<FileRoot>) -> Self {
        Self { root }
    }

    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        self.root.read(path)
    }
}
