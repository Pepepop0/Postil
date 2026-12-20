//! GitLab extension: merge requests (assigned or in review) and assigned issues, read-only.

use std::cell::RefCell;

use postil_sdk::{Card, Event, Guest, SettingsSpec, export, host};

pub mod mapping;
pub mod settings;

use settings::Config;

thread_local! {
    static CONFIG: RefCell<Config> = const { RefCell::new(Config { base_url: None }) };
    static LAST_CARD: RefCell<Option<Card>> = const { RefCell::new(None) };
}

struct GitLab;

fn base_url() -> Result<String, String> {
    CONFIG.with(|config| {
        (config.borrow().base_url.clone()).ok_or_else(|| "missing config key base_url".to_owned())
    })
}

fn get(name: &str, url: &str) -> Result<Vec<u8>, String> {
    let response = host::http_get(url, &[]).map_err(|e| mapping::label_error(name, e))?;
    mapping::check_status(response.status).map_err(|e| mapping::label_error(name, e))?;
    Ok(response.body)
}

fn test_connection() -> String {
    let user = base_url().and_then(|base| get("user", &mapping::user_url(&base)));
    settings::connection_notice(user)
}

fn fetch() -> Result<Card, String> {
    let base = base_url()?;
    let user = get("user", &mapping::user_url(&base))?;
    let username = mapping::parse_username(&user).map_err(|e| mapping::label_error("user", e))?;
    let assigned = get(
        "merge requests",
        &mapping::assigned_merge_requests_url(&base),
    )?;
    let review_url = mapping::review_merge_requests_url(&base, &username);
    let review = get("review merge requests", &review_url)?;
    let issues = get("issues", &mapping::issues_url(&base))?;
    let parse_mrs = |body: &[u8], badge| {
        mapping::parse_merge_requests(body, badge)
            .map_err(|e| mapping::label_error("merge requests", e))
    };
    let merge_requests = mapping::merge_unique(
        parse_mrs(&assigned, None)?,
        parse_mrs(&review, Some("Review"))?,
    );
    let issues = mapping::parse_issues(&issues).map_err(|e| mapping::label_error("issues", e))?;
    Ok(mapping::card(merge_requests, issues))
}

impl Guest for GitLab {
    fn settings() -> SettingsSpec {
        CONFIG.with(|config| settings::spec(&config.borrow()))
    }

    fn update(event: Event) -> Result<Card, String> {
        match event {
            Event::Init(fields) | Event::SettingsChanged(fields) => {
                CONFIG.with(|config| *config.borrow_mut() = Config::from_fields(&fields));
            }
            Event::SettingsAction(id) if id == settings::TEST_CONNECTION => {
                return Ok(settings::notice_card(test_connection()));
            }
            // A size change must not hit the network again: show what was fetched last.
            Event::Resized(_) => {
                if let Some(card) = LAST_CARD.with(|last| last.borrow().clone()) {
                    return Ok(card);
                }
            }
            _ => {}
        }
        let card = fetch()?;
        LAST_CARD.with(|last| *last.borrow_mut() = Some(card.clone()));
        Ok(card)
    }
}

export!(GitLab);
