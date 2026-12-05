//! Fakes and helpers shared by the host integration tests.

#![allow(dead_code)]

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use postil_host::ports::{HttpRequest, HttpResponse, SecretStore, Transport, UrlOpener};
use postil_host::testing::install_extension;
use postil_host::{CallError, Card, Component, Event, Host, Limits, Ports};
use url::Url;

pub type RecordedRequest = (String, Vec<(String, String)>);

#[derive(Default)]
pub struct FakeTransport {
    pub status: Mutex<u16>,
    pub requests: Mutex<Vec<RecordedRequest>>,
}

impl Transport for FakeTransport {
    fn get(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        let url = request.url.to_string();
        self.requests.lock().unwrap().push((url, request.headers));
        let status = *self.status.lock().unwrap();
        Ok(HttpResponse {
            status: if status == 0 { 200 } else { status },
            body: b"payload".to_vec(),
        })
    }
}

#[derive(Default)]
pub struct FakeSecrets {
    pub failure: Option<String>,
}

impl SecretStore for FakeSecrets {
    fn get(&self, _extension: &str, _name: &str) -> Result<String, String> {
        self.failure
            .clone()
            .map_or_else(|| Ok("s3cr3t".to_owned()), Err)
    }

    fn set(&self, _extension: &str, _name: &str, _value: &str) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeOpener {
    pub opened: Mutex<Vec<String>>,
}

impl UrlOpener for FakeOpener {
    fn open(&self, url: &Url) -> Result<(), String> {
        self.opened.lock().unwrap().push(url.to_string());
        Ok(())
    }
}

pub struct Fakes {
    pub transport: Arc<FakeTransport>,
    pub opener: Arc<FakeOpener>,
    pub ports: Ports,
}

pub fn fakes(secrets: FakeSecrets) -> Fakes {
    let transport = Arc::new(FakeTransport::default());
    let opener = Arc::new(FakeOpener::default());
    let ports = Ports {
        transport: transport.clone(),
        secrets: Arc::new(secrets),
        opener: opener.clone(),
    };
    Fakes {
        transport,
        opener,
        ports,
    }
}

pub fn host(ports: Ports, data_root: &Path, call_timeout: Duration) -> Host {
    Host::new(ports, data_root.to_owned(), Limits { call_timeout }).unwrap()
}

/// Installs the fixture with `config`, runs `init`, then one action, on a fresh host.
pub fn run_action(fakes: &Fakes, config: &str, action: &str) -> Result<Card, CallError> {
    let dir = tempfile::tempdir().unwrap();
    let extensions = dir.path().join("extensions");
    let ext_dir = install_extension(&extensions, "fixture", config);
    let host = host(
        fakes.ports.clone(),
        &dir.path().join("data"),
        Duration::from_secs(5),
    );
    let extension = host.load(&ext_dir).expect("fixture must load");
    let mut instance = extension.instantiate().unwrap();
    instance.update(extension_init(&extension)).expect("init");
    instance.update(Event::Action(action.to_owned()))
}

fn extension_init(extension: &postil_host::Extension) -> Event {
    Event::Init(extension.config.clone())
}

pub fn card_text(card: &Card) -> String {
    card.body
        .iter()
        .filter_map(|component| match component {
            Component::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}
