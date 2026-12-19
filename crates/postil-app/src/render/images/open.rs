//! Opening an image in the desktop viewer. The viewer never gets a path of the extension's
//! files root: it gets a copy that was read through the confined reader.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use super::{ImageStore, Opener, is_safe_path};

/// Longest file extension kept on a copy.
const MAX_EXTENSION: usize = 8;

/// Launches `xdg-open` and reaps it in the background.
pub(super) fn xdg_opener() -> Opener {
    Rc::new(|file: &Path| {
        let mut child = Command::new("xdg-open")
            .arg(file)
            .spawn()
            .map_err(|e| format!("cannot launch xdg-open: {e}"))?;
        std::thread::spawn(move || child.wait());
        Ok(())
    })
}

pub(super) fn default_scratch() -> PathBuf {
    std::env::temp_dir().join("postil-images")
}

impl ImageStore {
    /// Where copies for the viewer are written.
    pub fn with_scratch(mut self, dir: PathBuf) -> Self {
        self.scratch = dir;
        self
    }

    /// What launches the viewer on a copy.
    pub fn with_opener(mut self, opener: Opener) -> Self {
        self.opener = opener;
        self
    }

    /// Writes the image to the scratch folder and returns that file. Fails for paths that are
    /// not safe (`..`, absolute, schemes) and for anything the reader refuses (symlinks that
    /// leave the files root).
    pub fn viewable_copy(&self, path: &str) -> Result<PathBuf, String> {
        if !is_safe_path(path) {
            return Err(format!("refused image path '{path}'"));
        }
        let bytes = match self.reader.read(path)? {
            Some(bytes) if !bytes.is_empty() => bytes,
            _ => return Err(format!("image '{path}' not found")),
        };
        std::fs::create_dir_all(&self.scratch)
            .map_err(|e| format!("cannot create {}: {e}", self.scratch.display()))?;
        let file = self.scratch.join(copy_name(path));
        std::fs::write(&file, bytes)
            .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        Ok(file)
    }

    pub fn open(&self, path: &str) -> Result<(), String> {
        let file = self.viewable_copy(path)?;
        (self.opener)(&file)
    }
}

/// A name that is the same for the same image path and never longer than a file name may be.
fn copy_name(path: &str) -> String {
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    let name = path.rsplit('/').next().unwrap_or(path);
    let extension = name
        .rsplit_once('.')
        .map(|(_, extension)| extension)
        .filter(|ext| ext.len() <= MAX_EXTENSION && ext.chars().all(|c| c.is_ascii_alphanumeric()));
    match extension {
        Some(extension) => format!("{:016x}.{extension}", hasher.finish()),
        None => format!("{:016x}", hasher.finish()),
    }
}
