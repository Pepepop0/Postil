//! Jira Cloud extension: issues matching a JQL query (read-only).

use std::cell::RefCell;

use postil_sdk::{Card, Event, Field, Guest, config_value, export, host};

pub mod mapping;

thread_local! {
    static CONFIG: RefCell<Vec<Field>> = const { RefCell::new(Vec::new()) };
}

struct Jira;

fn settings() -> Result<(String, String), String> {
    CONFIG.with(|config| {
        let config = config.borrow();
        let base_url = config_value(&config, "base_url").ok_or("missing config key base_url")?;
        let jql = config_value(&config, "jql").unwrap_or(mapping::DEFAULT_JQL);
        Ok((base_url.to_owned(), jql.to_owned()))
    })
}

fn fetch() -> Result<Card, String> {
    let (base_url, jql) = settings()?;
    let response = host::http_get(&mapping::search_url(&base_url, &jql), &[])?;
    mapping::card(&base_url, response.status, &response.body)
}

impl Guest for Jira {
    fn update(event: Event) -> Result<Card, String> {
        if let Event::Init(fields) = event {
            CONFIG.with(|config| *config.borrow_mut() = fields);
        }
        fetch()
    }
}

export!(Jira);
