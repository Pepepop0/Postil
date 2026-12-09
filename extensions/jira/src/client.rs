//! Typed GET requests with per-request error labels.

use serde::de::DeserializeOwned;

use crate::http::Http;

pub struct Client {
    http: Box<dyn Http>,
}

pub fn status_text(status: u16) -> String {
    match status {
        400 => "400: invalid request".to_owned(),
        401 => "401: token rejected".to_owned(),
        403 => "403: access forbidden".to_owned(),
        404 => "404: not found".to_owned(),
        429 => "429: rate limited, try again later".to_owned(),
        other => format!("{other}: unexpected response from Jira"),
    }
}

impl Client {
    pub fn new(http: Box<dyn Http>) -> Self {
        Self { http }
    }

    /// Host errors (keyring, allow-list, ...) pass through unchanged; the rest carry `label`.
    pub fn json<T: DeserializeOwned>(&self, label: &str, url: &str) -> Result<T, String> {
        let response = self.http.get(url)?;
        if !(200..300).contains(&response.status) {
            return Err(format!("{label}: {}", status_text(response.status)));
        }
        serde_json::from_slice(&response.body)
            .map_err(|error| format!("{label}: invalid response: {error}"))
    }
}
