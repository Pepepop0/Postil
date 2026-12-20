//! Pure GitLab logic: request URL building and response mapping.

use postil_sdk::{Button, Card, ColorStyle, Component, Item, ItemsSpec, percent_encode};
use serde::Deserialize;

const PER_PAGE: u32 = 20;

fn api(base_url: &str, path: &str) -> String {
    format!("{}/api/v4/{path}", base_url.trim_end_matches('/'))
}

pub fn user_url(base_url: &str) -> String {
    api(base_url, "user")
}

pub fn assigned_merge_requests_url(base_url: &str) -> String {
    let query = format!("scope=assigned_to_me&state=opened&per_page={PER_PAGE}");
    api(base_url, &format!("merge_requests?{query}"))
}

pub fn review_merge_requests_url(base_url: &str, username: &str) -> String {
    let username = percent_encode(username);
    let query = format!("scope=all&state=opened&reviewer_username={username}&per_page={PER_PAGE}");
    api(base_url, &format!("merge_requests?{query}"))
}

pub fn issues_url(base_url: &str) -> String {
    let query = format!("scope=assigned_to_me&state=opened&per_page={PER_PAGE}");
    api(base_url, &format!("issues?{query}"))
}

/// Prefixes an error with the name of the request that produced it.
pub fn label_error(request: &str, error: String) -> String {
    format!("{request}: {error}")
}

/// Maps a non-2xx status to a short readable error.
pub fn check_status(status: u16) -> Result<(), String> {
    match status {
        200..=299 => Ok(()),
        401 => Err("401: token rejected".to_owned()),
        403 => Err("403: access forbidden".to_owned()),
        429 => Err("429: rate limited, try again later".to_owned()),
        other => Err(format!("{other}: unexpected response from GitLab")),
    }
}

#[derive(Deserialize)]
struct User {
    username: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct References {
    full: String,
}

#[derive(Deserialize)]
struct Entry {
    iid: u64,
    title: String,
    web_url: String,
    #[serde(default)]
    draft: bool,
    references: Option<References>,
}

fn parse<T: for<'de> Deserialize<'de>>(body: &[u8]) -> Result<T, String> {
    serde_json::from_slice(body).map_err(|error| format!("invalid response from GitLab: {error}"))
}

pub fn parse_username(body: &[u8]) -> Result<String, String> {
    parse::<User>(body).map(|user| user.username)
}

/// The display name of the account, falling back to the username.
pub fn parse_name(body: &[u8]) -> Result<String, String> {
    parse::<User>(body).map(|user| match user.name.trim() {
        "" => user.username,
        name => name.to_owned(),
    })
}

fn to_item(entry: Entry, marker: char, badge: Option<&str>) -> Item {
    let subtitle = entry.references.map_or_else(
        || format!("{marker}{}", entry.iid),
        |reference| reference.full,
    );
    let badge = if entry.draft { Some("Draft") } else { badge };
    Item {
        id: entry.web_url.clone(),
        title: entry.title,
        subtitle: Some(subtitle),
        meta: None,
        badge: badge.map(str::to_owned),
        url: Some(entry.web_url),
        color: None,
        pinned: false,
        selected: false,
        menu: Vec::new(),
        checkbox: None,
    }
}

pub fn parse_merge_requests(body: &[u8], badge: Option<&str>) -> Result<Vec<Item>, String> {
    let entries: Vec<Entry> = parse(body)?;
    Ok(entries
        .into_iter()
        .map(|e| to_item(e, '!', badge))
        .collect())
}

pub fn parse_issues(body: &[u8]) -> Result<Vec<Item>, String> {
    let entries: Vec<Entry> = parse(body)?;
    Ok(entries.into_iter().map(|e| to_item(e, '#', None)).collect())
}

/// Appends `extra` items whose url is not already in `items`.
pub fn merge_unique(mut items: Vec<Item>, extra: Vec<Item>) -> Vec<Item> {
    for item in extra {
        if !items.iter().any(|known| known.url == item.url) {
            items.push(item);
        }
    }
    items
}

fn items_spec(items: Vec<Item>) -> ItemsSpec {
    ItemsSpec {
        items,
        reorderable: false,
        color_style: ColorStyle::Bar,
    }
}

pub fn card(merge_requests: Vec<Item>, issues: Vec<Item>) -> Card {
    Card {
        title: "GitLab".to_owned(),
        body: vec![
            Component::Text("Merge requests".to_owned()),
            Component::Items(items_spec(merge_requests)),
            Component::Text("Issues".to_owned()),
            Component::Items(items_spec(issues)),
        ],
        buttons: vec![Button {
            id: "refresh".to_owned(),
            label: "Atualizar".to_owned(),
            active: false,
            color: None,
            drop_target: false,
        }],
        shortcuts: Vec::new(),
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}
