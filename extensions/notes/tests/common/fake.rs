//! In-memory `Files` with the host's semantics.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use notes::{Entry, Files};

pub const META: &str = ".postil-notes.json";

#[derive(Default)]
struct Inner {
    files: BTreeMap<String, (Vec<u8>, u64)>,
    dirs: BTreeSet<String>,
    reads: Vec<String>,
    failing: BTreeSet<String>,
}

#[derive(Clone)]
pub struct FakeFiles {
    inner: Rc<RefCell<Inner>>,
    clock: Rc<Cell<u64>>,
}

fn parent(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(dir, _)| dir)
}

impl FakeFiles {
    pub fn new(clock: Rc<Cell<u64>>) -> Self {
        Self {
            inner: Rc::default(),
            clock,
        }
    }

    pub fn put(&self, path: &str, text: &str) {
        self.put_at(path, text, self.clock.get());
    }

    pub fn put_at(&self, path: &str, text: &str, modified: u64) {
        let mut inner = self.inner.borrow_mut();
        inner
            .files
            .insert(path.to_owned(), (text.as_bytes().to_vec(), modified));
    }

    pub fn remove(&self, path: &str) {
        self.inner.borrow_mut().files.remove(path);
    }

    pub fn text(&self, path: &str) -> Option<String> {
        let inner = self.inner.borrow();
        let (bytes, _) = inner.files.get(path)?;
        Some(String::from_utf8_lossy(bytes).into_owned())
    }

    pub fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        Some(self.inner.borrow().files.get(path)?.0.clone())
    }

    pub fn exists(&self, path: &str) -> bool {
        self.inner.borrow().files.contains_key(path)
    }

    /// Names directly inside `dir`, folders included.
    pub fn names(&self, dir: &str) -> Vec<String> {
        let entries = self.list(dir).unwrap_or_default();
        entries.into_iter().map(|entry| entry.name).collect()
    }

    pub fn fail_writes_to(&self, path: &str) {
        self.inner.borrow_mut().failing.insert(path.to_owned());
    }

    pub fn stop_failing(&self) {
        self.inner.borrow_mut().failing.clear();
    }

    pub fn reads(&self) -> Vec<String> {
        self.inner.borrow().reads.clone()
    }

    pub fn clear_reads(&self) {
        self.inner.borrow_mut().reads.clear();
    }

    /// The parsed `.postil-notes.json`.
    pub fn meta(&self) -> serde_json::Value {
        let text = self.text(META).expect("metadata file");
        serde_json::from_str(&text).expect("valid metadata")
    }
}

impl Files for FakeFiles {
    fn list(&self, dir: &str) -> Result<Vec<Entry>, String> {
        let inner = self.inner.borrow();
        let prefix = if dir.is_empty() {
            String::new()
        } else {
            format!("{dir}/")
        };
        let mut found: BTreeMap<String, Entry> = BTreeMap::new();
        for (path, (data, modified)) in &inner.files {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            let (name, is_dir) = match rest.split_once('/') {
                Some((first, _)) => (first, true),
                None => (rest, false),
            };
            let entry = Entry {
                name: name.to_owned(),
                is_dir,
                modified: *modified,
                size: data.len() as u64,
            };
            found.insert(name.to_owned(), entry);
        }
        for known in &inner.dirs {
            let Some(rest) = known.strip_prefix(&prefix) else {
                continue;
            };
            let name = rest.split('/').next().unwrap_or(rest);
            found.entry(name.to_owned()).or_insert(Entry {
                name: name.to_owned(),
                is_dir: true,
                modified: 0,
                size: 0,
            });
        }
        if found.is_empty() && !dir.is_empty() && !inner.dirs.contains(dir) {
            return Err(format!("cannot list '{dir}'"));
        }
        Ok(found.into_values().collect())
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        let mut inner = self.inner.borrow_mut();
        inner.reads.push(path.to_owned());
        Ok(inner.files.get(path).map(|(data, _)| data.clone()))
    }

    fn write(&self, path: &str, data: &[u8]) -> Result<(), String> {
        if self.inner.borrow().failing.contains(path) {
            return Err(format!("cannot write '{path}'"));
        }
        let mut inner = self.inner.borrow_mut();
        if let Some(dir) = parent(path) {
            inner.dirs.insert(dir.to_owned());
        }
        inner
            .files
            .insert(path.to_owned(), (data.to_vec(), self.clock.get()));
        Ok(())
    }

    fn delete(&self, path: &str) -> Result<(), String> {
        let mut inner = self.inner.borrow_mut();
        if inner.files.remove(path).is_some() {
            return Ok(());
        }
        let prefix = format!("{path}/");
        let busy = inner.files.keys().any(|name| name.starts_with(&prefix));
        if busy || !inner.dirs.remove(path) {
            return Err(format!("cannot delete '{path}'"));
        }
        Ok(())
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        let mut inner = self.inner.borrow_mut();
        if inner.files.contains_key(to) {
            return Err(format!("'{to}' already exists"));
        }
        let entry = inner
            .files
            .remove(from)
            .ok_or_else(|| format!("cannot rename '{from}'"))?;
        inner.files.insert(to.to_owned(), entry);
        Ok(())
    }

    fn mkdir(&self, path: &str) -> Result<(), String> {
        self.inner.borrow_mut().dirs.insert(path.to_owned());
        Ok(())
    }
}
