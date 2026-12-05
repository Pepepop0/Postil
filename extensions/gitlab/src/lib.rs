//! GitLab extension: merge requests (assigned or in review) and assigned issues, read-only.

use std::cell::RefCell;

use postil_sdk::{Card, Event, Field, Guest, config_value, export, host};

pub mod mapping;

thread_local! {
    static CONFIG: RefCell<Vec<Field>> = const { RefCell::new(Vec::new()) };
}

struct GitLab;

fn base_url() -> Result<String, String> {
    CONFIG.with(|config| {
        config_value(&config.borrow(), "base_url")
            .map(str::to_owned)
            .ok_or_else(|| "missing config key base_url".to_owned())
    })
}

fn get(url: &str) -> Result<Vec<u8>, String> {
    let response = host::http_get(url, &[])?;
    mapping::check_status(response.status)?;
    Ok(response.body)
}

fn fetch() -> Result<Card, String> {
    let base = base_url()?;
    let username = mapping::parse_username(&get(&mapping::user_url(&base))?)?;
    let assigned = get(&mapping::assigned_merge_requests_url(&base))?;
    let review = get(&mapping::review_merge_requests_url(&base, &username))?;
    let issues = get(&mapping::issues_url(&base))?;
    let merge_requests = mapping::merge_unique(
        mapping::parse_merge_requests(&assigned, None)?,
        mapping::parse_merge_requests(&review, Some("Review"))?,
    );
    Ok(mapping::card(
        merge_requests,
        mapping::parse_issues(&issues)?,
    ))
}

impl Guest for GitLab {
    fn update(event: Event) -> Result<Card, String> {
        if let Event::Init(fields) = event {
            CONFIG.with(|config| *config.borrow_mut() = fields);
        }
        fetch()
    }
}

export!(GitLab);
