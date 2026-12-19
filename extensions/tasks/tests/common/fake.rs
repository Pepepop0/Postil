//! In-memory ports: storage with the host's semantics, a recording notifier.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use tasks::{Notifier, Storage};

#[derive(Clone, Default)]
pub struct FakeStorage {
    files: Rc<RefCell<BTreeMap<String, Vec<u8>>>>,
}

impl FakeStorage {
    pub fn put(&self, name: &str, text: &str) {
        self.files
            .borrow_mut()
            .insert(name.to_owned(), text.as_bytes().to_vec());
    }

    pub fn text(&self, name: &str) -> Option<String> {
        let files = self.files.borrow();
        Some(String::from_utf8_lossy(files.get(name)?).into_owned())
    }

    /// The parsed JSON of a stored file.
    pub fn json(&self, name: &str) -> serde_json::Value {
        let text = self.text(name).unwrap_or_else(|| panic!("{name} missing"));
        serde_json::from_str(&text).expect("valid json")
    }
}

impl Storage for FakeStorage {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        Ok(self.files.borrow().get(name).cloned())
    }

    fn write(&self, name: &str, data: &[u8]) -> Result<(), String> {
        self.files
            .borrow_mut()
            .insert(name.to_owned(), data.to_vec());
        Ok(())
    }
}

#[derive(Clone, Default)]
pub struct FakeNotifier {
    sent: Rc<RefCell<Vec<(String, String)>>>,
    failing: Rc<Cell<bool>>,
}

impl FakeNotifier {
    pub fn sent(&self) -> Vec<(String, String)> {
        self.sent.borrow().clone()
    }

    pub fn titles(&self) -> Vec<String> {
        self.sent
            .borrow()
            .iter()
            .map(|(title, _)| title.clone())
            .collect()
    }

    pub fn fail(&self, failing: bool) {
        self.failing.set(failing);
    }
}

impl Notifier for FakeNotifier {
    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        if self.failing.get() {
            return Err("notify-send failed".to_owned());
        }
        self.sent
            .borrow_mut()
            .push((title.to_owned(), body.to_owned()));
        Ok(())
    }
}
