//! File access port: the pure logic works over `Files`, the wasm glue binds it to the host.

use postil_sdk::host;

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub is_dir: bool,
    pub modified: u64,
    pub size: u64,
}

/// Paths are relative to the notes root. Semantics follow `files-*` in `ext.wit`: `read` gives
/// `None` when absent, `write` is atomic and creates parents, `rename` never overwrites,
/// `delete` removes a file or an empty folder, `mkdir` is idempotent.
pub trait Files {
    fn list(&self, dir: &str) -> Result<Vec<Entry>, String>;
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String>;
    fn write(&self, path: &str, data: &[u8]) -> Result<(), String>;
    fn delete(&self, path: &str) -> Result<(), String>;
    fn rename(&self, from: &str, to: &str) -> Result<(), String>;
    fn mkdir(&self, path: &str) -> Result<(), String>;
}

pub struct HostFiles;

impl Files for HostFiles {
    fn list(&self, dir: &str) -> Result<Vec<Entry>, String> {
        let entries = host::files_list(dir)?;
        Ok(entries
            .into_iter()
            .map(|entry| Entry {
                name: entry.name,
                is_dir: entry.is_dir,
                modified: entry.modified,
                size: entry.size,
            })
            .collect())
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        host::files_read(path)
    }

    fn write(&self, path: &str, data: &[u8]) -> Result<(), String> {
        host::files_write(path, data)
    }

    fn delete(&self, path: &str) -> Result<(), String> {
        host::files_delete(path)
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        host::files_rename(from, to)
    }

    fn mkdir(&self, path: &str) -> Result<(), String> {
        host::files_mkdir(path)
    }
}
