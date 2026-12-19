//! The host services the extension depends on, behind traits so the logic runs natively in tests.

use postil_sdk::host;

/// Named files in the extension's private storage. Writes are atomic.
pub trait Storage {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String>;
    fn write(&self, name: &str, data: &[u8]) -> Result<(), String>;
}

/// Desktop notifications; the host may refuse (no `notify-send`).
pub trait Notifier {
    fn notify(&self, title: &str, body: &str) -> Result<(), String>;
}

pub struct HostStorage;

impl Storage for HostStorage {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String> {
        host::storage_read(name)
    }

    fn write(&self, name: &str, data: &[u8]) -> Result<(), String> {
        host::storage_write(name, data)
    }
}

pub struct HostNotifier;

impl Notifier for HostNotifier {
    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        host::notify(title, body)
    }
}

/// Everything the app talks to; `clock` gives Unix seconds.
pub struct Ports {
    pub storage: Box<dyn Storage>,
    pub notifier: Box<dyn Notifier>,
    pub clock: Box<dyn Fn() -> u64>,
}
