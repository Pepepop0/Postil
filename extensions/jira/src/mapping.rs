//! Pure Jira logic: request URL building and response mapping.

use postil_sdk::{Button, Card, Component, Item, Metric};
use serde::Deserialize;

pub const DEFAULT_JQL: &str =
    "assignee = currentUser() AND resolution = Unresolved ORDER BY updated DESC";

const MAX_RESULTS: u32 = 20;

/// Percent-encodes everything except RFC 3986 unreserved characters.
pub fn encode_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(char::from(byte));
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub fn search_url(base_url: &str, jql: &str) -> String {
    let base = base_url.trim_end_matches('/');
    let jql = encode_component(jql);
    format!("{base}/rest/api/3/search/jql?jql={jql}&fields=summary,status&maxResults={MAX_RESULTS}")
}

/// Maps a non-2xx status to a short readable error.
pub fn status_error(status: u16) -> String {
    match status {
        401 => "401: token rejected".to_owned(),
        403 => "403: access forbidden".to_owned(),
        429 => "429: rate limited, try again later".to_owned(),
        other => format!("{other}: unexpected response from Jira"),
    }
}

#[derive(Deserialize)]
struct SearchResponse {
    issues: Vec<Issue>,
    #[serde(rename = "isLast", default = "default_true")]
    is_last: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
struct Issue {
    key: String,
    fields: Fields,
}

#[derive(Deserialize)]
struct Fields {
    summary: String,
    status: Option<Status>,
}

#[derive(Deserialize)]
struct Status {
    name: String,
}

pub fn card(base_url: &str, status: u16, body: &[u8]) -> Result<Card, String> {
    if !(200..300).contains(&status) {
        return Err(status_error(status));
    }
    let response: SearchResponse = serde_json::from_slice(body)
        .map_err(|error| format!("invalid response from Jira: {error}"))?;
    let base = base_url.trim_end_matches('/');
    let count = response.issues.len();
    let value = if response.is_last {
        count.to_string()
    } else {
        format!("{count}+")
    };
    let items = response
        .issues
        .into_iter()
        .map(|issue| Item {
            url: Some(format!("{base}/browse/{}", issue.key)),
            title: issue.fields.summary,
            subtitle: Some(issue.key),
            badge: issue.fields.status.map(|status| status.name),
            action: None,
        })
        .collect();
    Ok(Card {
        title: "Jira".to_owned(),
        body: vec![
            Component::Metric(Metric {
                label: "Abertas".to_owned(),
                value,
            }),
            Component::Items(items),
        ],
        buttons: vec![Button {
            id: "refresh".to_owned(),
            label: "Atualizar".to_owned(),
        }],
    })
}
