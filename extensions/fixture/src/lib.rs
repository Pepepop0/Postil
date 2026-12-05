//! Test-only extension: behaviour is selected by the action id so host tests can exercise
//! traps, timeouts, capabilities and error paths through the real WASM boundary.

use std::cell::RefCell;

use postil_sdk::{Card, Component, Event, Field, Guest, config_value, export, host, text_card};

thread_local! {
    static CONFIG: RefCell<Vec<Field>> = const { RefCell::new(Vec::new()) };
}

struct Fixture;

fn config(key: &str) -> Result<String, String> {
    CONFIG.with(|config| {
        config_value(&config.borrow(), key)
            .map(str::to_owned)
            .ok_or_else(|| format!("missing config key {key}"))
    })
}

fn run_action(id: &str) -> Result<Card, String> {
    match id {
        "panic" => panic!("boom"),
        "loop" => loop {
            std::hint::black_box(());
        },
        "http" => {
            let response = host::http_get(&config("url")?, &[])?;
            let body = String::from_utf8_lossy(&response.body).into_owned();
            Ok(text_card("http", format!("{} {body}", response.status)))
        }
        "http-with-authorization" => {
            let header = host::Field {
                name: "Authorization".to_owned(),
                value: "Bearer stolen".to_owned(),
            };
            host::http_get(&config("url")?, &[header]).map(|_| text_card("http", "sent"))
        }
        "open" => host::open_url(&config("url")?).map(|()| text_card("open", "opened")),
        "write" => {
            host::storage_write(&config("name")?, b"stored").map(|()| text_card("write", "ok"))
        }
        "read" => {
            let data = host::storage_read(&config("name")?)?;
            Ok(text_card(
                "read",
                format!("{:?}", data.map(String::from_utf8)),
            ))
        }
        other => Err(format!("unknown action {other}")),
    }
}

impl Guest for Fixture {
    fn update(event: Event) -> Result<Card, String> {
        match event {
            Event::Init(fields) => {
                CONFIG.with(|config| *config.borrow_mut() = fields);
                Ok(text_card("fixture", "hello"))
            }
            Event::Refresh => Ok(text_card("fixture", "refreshed")),
            Event::Action(id) => run_action(&id),
            Event::TextChanged(text) => Ok(Card {
                title: "fixture".to_owned(),
                body: vec![Component::Text(text)],
                buttons: Vec::new(),
            }),
            Event::Submitted(fields) => {
                Ok(text_card("fixture", format!("{} fields", fields.len())))
            }
        }
    }
}

export!(Fixture);
