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
        "files-write" => {
            host::files_write(&config("path")?, b"stored").map(|()| text_card("files", "ok"))
        }
        "files-read" => {
            let data = host::files_read(&config("path")?)?;
            Ok(text_card(
                "files",
                format!("{:?}", data.map(String::from_utf8)),
            ))
        }
        "files-list" => {
            let entries = host::files_list(&config("path")?)?;
            let names: Vec<String> = entries.into_iter().map(|e| e.name).collect();
            Ok(text_card("files", names.join(",")))
        }
        "files-delete" => host::files_delete(&config("path")?).map(|()| text_card("files", "ok")),
        "files-rename" => {
            host::files_rename(&config("path")?, &config("to")?).map(|()| text_card("files", "ok"))
        }
        "files-mkdir" => host::files_mkdir(&config("path")?).map(|()| text_card("files", "ok")),
        "post" => {
            let content_type = host::Field {
                name: "Content-Type".to_owned(),
                value: config("content_type")?,
            };
            let response = host::http_post(
                &config("post_url")?,
                &[content_type],
                config("body")?.as_bytes(),
            )?;
            Ok(text_card("post", response.status.to_string()))
        }
        "post-oversize" => {
            let content_type = host::Field {
                name: "content-type".to_owned(),
                value: "application/json".to_owned(),
            };
            let body = vec![b'x'; 1024 * 1024 + 1];
            host::http_post(&config("post_url")?, &[content_type], &body)
                .map(|response| text_card("post", response.status.to_string()))
        }
        "notify" => {
            host::notify(&config("title")?, &config("text")?).map(|()| text_card("notify", "sent"))
        }
        "fast-refresh" => {
            let mut card = text_card("fixture", "fast");
            card.refresh_secs = Some(1);
            Ok(card)
        }
        "plain" => Ok(text_card("fixture", "plain")),
        "config" => config(&config("key")?).map(|value| text_card("config", value)),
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

fn event_name(event: &Event) -> &'static str {
    match event {
        Event::InputChanged(_) => "input-changed",
        Event::InputSubmitted(_) => "input-submitted",
        Event::ItemClicked(_) => "item-clicked",
        Event::ItemMenu(_) => "item-menu",
        Event::Dropped(_) => "dropped",
        Event::AssetPasted(_) => "asset-pasted",
        _ => "other",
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
                shortcuts: Vec::new(),
                refresh_secs: None,
                notice: None,
            }),
            Event::Submitted(fields) => {
                Ok(text_card("fixture", format!("{} fields", fields.len())))
            }
            other => Ok(text_card(
                "fixture",
                format!("event {}", event_name(&other)),
            )),
        }
    }
}

export!(Fixture);
