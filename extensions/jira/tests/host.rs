//! The real wasm component under the real host, with fake ports and synthetic responses.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use postil_host::ports::{HttpRequest, HttpResponse, Notifier, SecretStore, Transport, UrlOpener};
use postil_host::testing::install_extension;
use postil_host::{Card, Component, Event, Host, Instance, Limits, Ports};
use url::Url;

fn fixture(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(path).unwrap()
}

#[derive(Default)]
struct FakeJira {
    requests: Mutex<Vec<HttpRequest>>,
}

impl Transport for FakeJira {
    fn get(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        let url = request.url.to_string();
        let file = if url.contains("/issue/DEMO-1/comment") {
            "comments.json"
        } else if url.contains("/issue/DEMO-1/worklog") {
            "worklog_demo1.json"
        } else if url.contains("/issue/DEMO-1?") {
            "issue.json"
        } else {
            "search.json"
        };
        self.requests.lock().unwrap().push(request);
        Ok(HttpResponse {
            status: 200,
            body: fixture(file),
        })
    }

    fn post(&self, _request: HttpRequest, _body: Vec<u8>) -> Result<HttpResponse, String> {
        Err("no writes in this fake".to_owned())
    }
}

struct FakeNotifier;

impl Notifier for FakeNotifier {
    fn notify(&self, _title: &str, _body: &str) -> Result<(), String> {
        Ok(())
    }
}

struct FakeSecrets;

impl SecretStore for FakeSecrets {
    fn get(&self, _extension: &str, _name: &str) -> Result<String, String> {
        Ok("tok3n".to_owned())
    }

    fn set(&self, _extension: &str, _name: &str, _value: &str) -> Result<(), String> {
        Ok(())
    }

    fn delete(&self, _extension: &str, _name: &str) -> Result<(), String> {
        Ok(())
    }

    fn exists(&self, _extension: &str, _name: &str) -> Result<bool, String> {
        Ok(true)
    }
}

struct FakeOpener;

impl UrlOpener for FakeOpener {
    fn open(&self, _url: &Url) -> Result<(), String> {
        Ok(())
    }
}

fn session(root: &std::path::Path, transport: Arc<FakeJira>) -> Instance {
    let ports = Ports {
        transport,
        secrets: Arc::new(FakeSecrets),
        opener: Arc::new(FakeOpener),
        notifier: Arc::new(FakeNotifier),
    };
    let limits = Limits {
        call_timeout: Duration::from_secs(5),
    };
    let host = Host::new(ports, root.join("data"), limits).unwrap();
    let extension = host.load(&root.join("extensions/jira")).unwrap();
    let mut instance = extension.instantiate().unwrap();
    let card = instance.update(extension.init_event()).unwrap();
    drop(card);
    instance
}

fn button_labels(card: &Card) -> Vec<String> {
    let row = card.body.iter().find_map(|component| match component {
        Component::Buttons(buttons) => Some(buttons),
        _ => None,
    });
    row.expect("chips")
        .iter()
        .map(|b| b.label.clone())
        .collect()
}

fn item_ids(card: &Card) -> Vec<String> {
    let list = card.body.iter().find_map(|component| match component {
        Component::Items(spec) => Some(spec),
        _ => None,
    });
    list.expect("items")
        .items
        .iter()
        .map(|i| i.id.clone())
        .collect()
}

#[test]
fn card_renders_from_synthetic_responses_through_the_wasm_host() {
    let dir = tempfile::tempdir().unwrap();
    let config = "base_url = \"https://demo.example.net\"\nemail = \"demo@example.net\"\nboard = 7\ndaily_hours = 7.5\n\n[filters]\n\"Meus bugs\" = \"type = Bug\"\n";
    install_extension(&dir.path().join("extensions"), "jira", config);
    let transport = Arc::new(FakeJira::default());
    let mut instance = session(dir.path(), transport.clone());

    let card = instance.update(Event::Refresh).unwrap();
    assert_eq!(card.title, "Jira");
    assert_eq!(item_ids(&card), ["DEMO-1", "DEMO-22", "DEMO-3"]);
    let chips = button_labels(&card);
    assert_eq!(chips.first().map(String::as_str), Some("Minhas abertas"));
    assert!(chips.contains(&"Meus bugs".to_owned()));

    let card = instance
        .update(Event::ItemClicked("DEMO-1".into()))
        .unwrap();
    let doc = card.body.iter().find_map(|c| match c {
        Component::Markdown(doc) => Some(doc),
        _ => None,
    });
    assert!(
        doc.expect("markdown")
            .source
            .contains("**Tempo gasto:** 1h 30m")
    );

    let requests = transport.requests.lock().unwrap();
    let auth = requests[0]
        .headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"));
    let (_, value) = auth.expect("authorization header injected by the host");
    // base64("demo@example.net:tok3n"): the email comes from the config, the token from the keyring.
    assert_eq!(value, "Basic ZGVtb0BleGFtcGxlLm5ldDp0b2szbg==");
    assert!(
        requests
            .iter()
            .all(|r| r.url.host_str() == Some("demo.example.net"))
    );
}
