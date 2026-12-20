//! Fake adapters and folder helpers shared by the state and settings tests: nothing here
//! reaches the network, the keyring or the real user directories.

#![allow(dead_code)]

use std::collections::HashMap;
use std::fs;
use std::sync::{Arc, Mutex};

use gpui::{Entity, TestAppContext, VisualTestContext};
use postil_app::app::Hub;
use postil_app::paths::Paths;
use postil_host::Ports;
use postil_host::ports::{HttpRequest, HttpResponse, Notifier, SecretStore, Transport, UrlOpener};
use url::Url;

struct NoNetwork;

impl Transport for NoNetwork {
    fn get(&self, _: HttpRequest) -> Result<HttpResponse, String> {
        Err("no network in tests".to_owned())
    }

    fn post(&self, _: HttpRequest, _: Vec<u8>) -> Result<HttpResponse, String> {
        Err("no network in tests".to_owned())
    }
}

struct Nowhere;

impl UrlOpener for Nowhere {
    fn open(&self, _: &Url) -> Result<(), String> {
        Ok(())
    }
}

impl Notifier for Nowhere {
    fn notify(&self, _: &str, _: &str) -> Result<(), String> {
        Ok(())
    }
}

/// An in-memory keyring; with a reason it behaves like a keyring that cannot be reached.
#[derive(Default)]
pub struct MemorySecrets {
    values: Mutex<HashMap<(String, String), String>>,
    unreachable: Option<String>,
}

impl MemorySecrets {
    pub fn unreachable(reason: &str) -> Self {
        Self {
            values: Mutex::default(),
            unreachable: Some(reason.to_owned()),
        }
    }

    pub fn stored(&self, extension: &str, name: &str) -> Option<String> {
        let values = self.values.lock().unwrap();
        values
            .get(&(extension.to_owned(), name.to_owned()))
            .cloned()
    }

    fn reachable(&self) -> Result<(), String> {
        self.unreachable.clone().map_or(Ok(()), Err)
    }
}

impl SecretStore for MemorySecrets {
    fn get(&self, extension: &str, name: &str) -> Result<String, String> {
        self.reachable()?;
        self.stored(extension, name)
            .ok_or_else(|| "no such secret".to_owned())
    }

    fn set(&self, extension: &str, name: &str, value: &str) -> Result<(), String> {
        self.reachable()?;
        let key = (extension.to_owned(), name.to_owned());
        self.values.lock().unwrap().insert(key, value.to_owned());
        Ok(())
    }

    fn delete(&self, extension: &str, name: &str) -> Result<(), String> {
        self.reachable()?;
        let key = (extension.to_owned(), name.to_owned());
        self.values.lock().unwrap().remove(&key);
        Ok(())
    }

    fn exists(&self, extension: &str, name: &str) -> Result<bool, String> {
        self.reachable()?;
        Ok(self.stored(extension, name).is_some())
    }
}

pub fn ports(secrets: Arc<MemorySecrets>) -> Ports {
    Ports {
        transport: Arc::new(NoNetwork),
        secrets,
        opener: Arc::new(Nowhere),
        notifier: Arc::new(Nowhere),
    }
}

/// A user home in a temp dir.
pub struct Home {
    dir: tempfile::TempDir,
}

impl Home {
    pub fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    pub fn paths(&self) -> Paths {
        Paths::under_home(self.dir.path())
    }

    /// A folder with a valid manifest and no wasm: it loads as an error card.
    pub fn install_manifest_only(&self, id: &str) {
        let dir = self.paths().extensions.join(id);
        fs::create_dir_all(&dir).unwrap();
        let manifest = format!(
            "id = \"{id}\"\ntitle = \"Ext {id}\"\ndescription = \"About {id}\"\nversion = \"0.1.0\"\nsdk = 4\n"
        );
        fs::write(dir.join("manifest.toml"), manifest).unwrap();
    }

    pub fn write_config_file(&self, name: &str, text: &str) {
        let dir = self.paths().config;
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(name), text).unwrap();
    }

    pub fn read_config_file(&self, name: &str) -> Option<String> {
        fs::read_to_string(self.paths().config.join(name)).ok()
    }
}

/// Opens a hub on `paths` with fake adapters.
pub fn open_hub(
    cx: &mut TestAppContext,
    paths: Paths,
    secrets: Arc<MemorySecrets>,
) -> (Entity<Hub>, &mut VisualTestContext) {
    let ports = ports(secrets);
    cx.add_window_view(move |window, cx| Hub::open_with(paths, ports, window, cx))
}
