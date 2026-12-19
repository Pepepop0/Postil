//! The extension's private storage port (the host keeps it per extension).

use postil_sdk::host;

pub trait Storage {
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, String>;
    fn write(&self, name: &str, data: &[u8]) -> Result<(), String>;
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
