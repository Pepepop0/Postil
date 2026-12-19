//! Opening an image in the desktop viewer. The viewer never gets a path of the extension's
//! files root: it gets a private copy that was read through the confined reader.

use std::cell::RefCell;
use std::fs::{DirBuilder, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;

use super::{ImageStore, Opener, is_safe_path};

/// Extensions of the formats the store decodes; a copy never gets any other.
const IMAGE_EXTENSIONS: [&str; 9] = [
    "png", "jpg", "jpeg", "webp", "gif", "svg", "bmp", "tif", "tiff",
];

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

/// A private folder (mode 0700, random name) made on first use, under `base`, and removed
/// with all its copies when the last store using it goes away.
pub(super) struct Scratch {
    base: PathBuf,
    dir: RefCell<Option<PathBuf>>,
}

impl Scratch {
    /// Under `$XDG_RUNTIME_DIR` when set, else the system temp folder.
    pub(super) fn default_base() -> Self {
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        Self::under(base)
    }

    pub(super) fn under(base: PathBuf) -> Self {
        Self {
            base,
            dir: RefCell::new(None),
        }
    }

    fn folder(&self) -> Result<PathBuf, String> {
        if let Some(dir) = self.dir.borrow().clone() {
            return Ok(dir);
        }
        let dir = self.base.join(format!("postil-{}", random_hex()?));
        DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        *self.dir.borrow_mut() = Some(dir.clone());
        Ok(dir)
    }

    /// Writes `bytes` to a new file (mode 0600, random name) and returns its path.
    fn write(&self, extension: &str, bytes: &[u8]) -> Result<PathBuf, String> {
        let file = self
            .folder()?
            .join(format!("{}.{extension}", random_hex()?));
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&file)
            .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        out.write_all(bytes)
            .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        Ok(file)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        if let Some(dir) = self.dir.get_mut() {
            // Best effort: the copies are temporary anyway.
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn random_hex() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")
        .and_then(|mut random| random.read_exact(&mut bytes))
        .map_err(|e| format!("cannot get random bytes: {e}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

impl ImageStore {
    /// Where the private folder for copies is made.
    pub fn with_scratch(mut self, base: PathBuf) -> Self {
        self.scratch = Rc::new(Scratch::under(base));
        self
    }

    /// What launches the viewer on a copy.
    pub fn with_opener(mut self, opener: Opener) -> Self {
        self.opener = opener;
        self
    }

    /// Writes a private copy of the image and returns that file. Fails for paths that are
    /// not safe (`..`, absolute, schemes), for extensions that are not images, and for
    /// anything the reader refuses (symlinks that leave the files root).
    pub fn viewable_copy(&self, path: &str) -> Result<PathBuf, String> {
        if !is_safe_path(path) {
            return Err(format!("refused image path '{path}'"));
        }
        let extension = image_extension(path).ok_or_else(|| format!("'{path}' is not an image"))?;
        let bytes = match self.reader.read(path)? {
            Some(bytes) if !bytes.is_empty() => bytes,
            _ => return Err(format!("image '{path}' not found")),
        };
        self.scratch.write(extension, &bytes)
    }

    pub fn open(&self, path: &str) -> Result<(), String> {
        let file = self.viewable_copy(path)?;
        (self.opener)(&file)
    }
}

/// The lowercase extension of `path` when it is a known image format.
fn image_extension(path: &str) -> Option<&'static str> {
    let name = path.rsplit('/').next()?;
    let (_, extension) = name.rsplit_once('.')?;
    let extension = extension.to_ascii_lowercase();
    IMAGE_EXTENSIONS
        .into_iter()
        .find(|known| *known == extension)
}
