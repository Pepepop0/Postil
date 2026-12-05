//! Per-extension file storage with validated names and atomic writes.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

const MAX_NAME_LEN: usize = 128;

pub struct Storage {
    root: PathBuf,
}

impl Storage {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        let path = self.path_of(name)?;
        match fs::read(path) {
            Ok(data) => Ok(Some(data)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("storage read failed: {e}")),
        }
    }

    /// Writes to a temp file in the same directory, syncs, then renames over the target.
    pub fn write(&self, name: &str, data: &[u8]) -> Result<(), String> {
        let path = self.path_of(name)?;
        fs::create_dir_all(&self.root).map_err(|e| format!("storage write failed: {e}"))?;
        let temp = self.root.join(format!(".{name}.tmp"));
        let write_temp = || -> std::io::Result<()> {
            let mut file = fs::File::create(&temp)?;
            file.write_all(data)?;
            file.sync_all()?;
            fs::rename(&temp, &path)
        };
        write_temp().map_err(|e| format!("storage write failed: {e}"))
    }

    fn path_of(&self, name: &str) -> Result<PathBuf, String> {
        let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c);
        let valid = !name.is_empty()
            && name.len() <= MAX_NAME_LEN
            && !name.starts_with('.')
            && name.chars().all(allowed);
        if !valid {
            return Err(format!("invalid storage name '{name}'"));
        }
        Ok(self.root.join(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::new(dir.path().to_owned());
        for name in ["../x", "a/b", "..", ".hidden", "", "A.txt", "a b"] {
            assert!(storage.write(name, b"x").is_err(), "accepted {name:?}");
            assert!(storage.read(name).is_err(), "accepted {name:?}");
        }
    }

    #[test]
    fn write_is_atomic() {
        let dir = tempfile::tempdir().unwrap();
        let storage = Storage::new(dir.path().to_owned());
        storage.write("note.md", b"old").unwrap();
        // A crash mid-write leaves only a stale temp file; the target must stay intact.
        fs::write(dir.path().join(".note.md.tmp"), b"half").unwrap();
        assert_eq!(storage.read("note.md").unwrap().unwrap(), b"old");
        storage.write("note.md", b"new").unwrap();
        assert_eq!(storage.read("note.md").unwrap().unwrap(), b"new");
        let leftovers = fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(leftovers, 1, "temp file must be renamed away");
    }

    #[test]
    fn missing_file_reads_as_none() {
        let dir = tempfile::tempdir().unwrap();
        assert!(
            Storage::new(dir.path().to_owned())
                .read("nope")
                .unwrap()
                .is_none()
        );
    }
}
