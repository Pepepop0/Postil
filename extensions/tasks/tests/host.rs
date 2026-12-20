//! The real wasm component under the real host, with a fake notifier: storage goes through
//! `storage-write`, time comes from the guest's clock.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{Duration as Span, Utc};
use postil_host::ports::{HttpRequest, HttpResponse, Notifier, SecretStore, Transport, UrlOpener};
use postil_host::testing::install_extension;
use postil_host::{Card, Component, Event, Field, Host, Instance, Limits, Ports};
use url::Url;

struct NoNetwork;

impl Transport for NoNetwork {
    fn get(&self, _request: HttpRequest) -> Result<HttpResponse, String> {
        Err("tasks never use the network".to_owned())
    }

    fn post(&self, _request: HttpRequest, _body: Vec<u8>) -> Result<HttpResponse, String> {
        Err("tasks never use the network".to_owned())
    }
}

struct NoSecrets;

impl SecretStore for NoSecrets {
    fn get(&self, _extension: &str, _name: &str) -> Result<String, String> {
        Err("no secrets".to_owned())
    }

    fn set(&self, _extension: &str, _name: &str, _value: &str) -> Result<(), String> {
        Err("no secrets".to_owned())
    }

    fn delete(&self, _extension: &str, _name: &str) -> Result<(), String> {
        Err("no secrets".to_owned())
    }

    fn exists(&self, _extension: &str, _name: &str) -> Result<bool, String> {
        Err("no secrets".to_owned())
    }
}

struct NoOpener;

impl UrlOpener for NoOpener {
    fn open(&self, _url: &Url) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Default)]
struct Recorder {
    sent: Mutex<Vec<(String, String)>>,
    failing: AtomicBool,
}

impl Recorder {
    fn count(&self) -> usize {
        self.sent.lock().unwrap().len()
    }
}

impl Notifier for Recorder {
    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        if self.failing.load(Ordering::SeqCst) {
            return Err("notify-send failed".to_owned());
        }
        self.sent
            .lock()
            .unwrap()
            .push((title.to_owned(), body.to_owned()));
        Ok(())
    }
}

struct Session {
    _dir: tempfile::TempDir,
    _host: Host,
    extension: postil_host::Extension,
    recorder: Arc<Recorder>,
}

fn session() -> Session {
    let dir = tempfile::tempdir().unwrap();
    install_extension(&dir.path().join("extensions"), "tasks", "");
    let recorder = Arc::new(Recorder::default());
    let ports = Ports {
        transport: Arc::new(NoNetwork),
        secrets: Arc::new(NoSecrets),
        opener: Arc::new(NoOpener),
        notifier: recorder.clone(),
    };
    let limits = Limits {
        call_timeout: Duration::from_secs(5),
    };
    let host = Host::new(ports, dir.path().join("data"), limits).unwrap();
    let extension = host.load(&dir.path().join("extensions/tasks")).unwrap();
    Session {
        _dir: dir,
        _host: host,
        extension,
        recorder,
    }
}

fn start(session: &Session) -> Instance {
    let mut instance = session.extension.instantiate().unwrap();
    let init = Event::Init(vec![
        Field {
            name: "host.utc_offset_secs".to_owned(),
            value: "0".to_owned(),
        },
        Field {
            name: "morning_summary".to_owned(),
            value: "false".to_owned(),
        },
    ]);
    instance.update(init).unwrap();
    instance
}

fn titles(card: &Card) -> Vec<String> {
    card.body
        .iter()
        .filter_map(|component| match component {
            Component::Items(spec) => Some(spec.items.iter().map(|item| item.title.clone())),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Quick-add text for a task whose time was two minutes ago in UTC (the offset sent in `init`).
fn due_two_minutes_ago(title: &str) -> String {
    let moment = Utc::now() - Span::minutes(2);
    format!(
        "{title} {} {}",
        moment.format("%d/%m/%Y"),
        moment.format("%H:%M")
    )
}

fn add(instance: &mut Instance, text: &str) -> Card {
    let event = Event::InputSubmitted(Field {
        name: "capture".to_owned(),
        value: text.to_owned(),
    });
    instance.update(event).unwrap()
}

#[test]
fn reminder_reaches_the_host_notifier_once_and_tasks_persist() {
    let session = session();
    let mut instance = start(&session);
    let card = add(&mut instance, &due_two_minutes_ago("Ligar"));
    assert_eq!(card.title, "Tarefas");
    assert_eq!(card.refresh_secs, Some(30));

    instance.update(Event::Refresh).unwrap();
    instance.update(Event::Refresh).unwrap();
    assert_eq!(session.recorder.count(), 1);
    let (title, _) = session.recorder.sent.lock().unwrap()[0].clone();
    assert_eq!(title, "Lembrete: Ligar");

    // A restart reads tasks.json and reminders.json back: same task, no second notification.
    let mut restarted = start(&session);
    restarted.update(Event::Refresh).unwrap();
    assert_eq!(session.recorder.count(), 1);
    let all = restarted
        .update(Event::Action("view:todas".to_owned()))
        .unwrap();
    assert_eq!(titles(&all), ["Ligar"]);
}

#[test]
fn failed_host_notification_is_retried_on_the_next_refresh() {
    let session = session();
    session.recorder.failing.store(true, Ordering::SeqCst);
    let mut instance = start(&session);
    add(&mut instance, &due_two_minutes_ago("Remédio"));
    instance.update(Event::Refresh).unwrap();
    assert_eq!(session.recorder.count(), 0);

    session.recorder.failing.store(false, Ordering::SeqCst);
    instance.update(Event::Refresh).unwrap();
    instance.update(Event::Refresh).unwrap();
    assert_eq!(session.recorder.count(), 1);
}
