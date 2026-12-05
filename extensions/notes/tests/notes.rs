use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use postil_host::ports::{HttpRequest, HttpResponse, SecretStore, Transport, UrlOpener};
use postil_host::testing::install_extension;
use postil_host::{Card, Component, Event, Host, Limits, Ports};
use url::Url;

struct NoNetwork;

impl Transport for NoNetwork {
    fn get(&self, _request: HttpRequest) -> Result<HttpResponse, String> {
        Err("no network in notes tests".to_owned())
    }
}

impl SecretStore for NoNetwork {
    fn get(&self, _extension: &str, _name: &str) -> Result<String, String> {
        Err("no secrets in notes tests".to_owned())
    }

    fn set(&self, _extension: &str, _name: &str, _value: &str) -> Result<(), String> {
        Ok(())
    }
}

impl UrlOpener for NoNetwork {
    fn open(&self, _url: &Url) -> Result<(), String> {
        Ok(())
    }
}

fn new_host(data_root: &Path) -> Host {
    let fake = Arc::new(NoNetwork);
    let ports = Ports {
        transport: fake.clone(),
        secrets: fake.clone(),
        opener: fake,
    };
    let limits = Limits {
        call_timeout: Duration::from_secs(5),
    };
    Host::new(ports, data_root.to_owned(), limits).unwrap()
}

fn markdown(card: &Card) -> (String, bool) {
    match &card.body[0] {
        Component::Markdown(doc) => (doc.source.clone(), doc.editable),
        other => panic!("expected markdown, got {other:?}"),
    }
}

fn session(root: &Path) -> postil_host::Instance {
    let ext_dir = root.join("extensions/notes");
    let extension = new_host(&root.join("data")).load(&ext_dir).unwrap();
    let mut instance = extension.instantiate().unwrap();
    instance.update(Event::Init(Vec::new())).unwrap();
    instance
}

#[test]
fn edit_persists_across_restart() {
    let dir = tempfile::tempdir().unwrap();
    install_extension(&dir.path().join("extensions"), "notes", "");
    let mut first = session(dir.path());
    first
        .update(Event::TextChanged("# hello\nworld".into()))
        .unwrap();
    drop(first);

    let mut second = session(dir.path());
    let card = second.update(Event::Init(Vec::new())).unwrap();
    assert_eq!(markdown(&card), ("# hello\nworld".to_owned(), false));
}

#[test]
fn toggle_flips_editable_and_button_label() {
    let dir = tempfile::tempdir().unwrap();
    install_extension(&dir.path().join("extensions"), "notes", "");
    let mut instance = session(dir.path());

    let card = instance
        .update(Event::Action("toggle-edit".into()))
        .unwrap();
    assert!(markdown(&card).1);
    assert_eq!(card.buttons[0].label, "Ler");

    let card = instance
        .update(Event::Action("toggle-edit".into()))
        .unwrap();
    assert!(!markdown(&card).1);
    assert_eq!(card.buttons[0].label, "Editar");
}
