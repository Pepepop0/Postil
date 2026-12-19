//! Typed requests with per-request error labels: GETs decoded as JSON, and the worklog POST.

use serde::de::DeserializeOwned;

use crate::endpoints::{Method, Request};
use crate::http::{Http, Response};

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

/// A request that reached Jira: its decoded body, or the non-2xx status it answered with.
pub type Answer<T> = Result<T, u16>;

impl Client {
    pub fn new(http: Box<dyn Http>) -> Self {
        Self { http }
    }

    /// Host errors (keyring, allow-list, ...) pass through unchanged; the rest carry `label`.
    pub fn json<T: DeserializeOwned>(
        &self,
        label: &str,
        base: &str,
        request: &Request,
    ) -> Result<T, String> {
        self.answer(label, base, request)?
            .map_err(|status| format!("{label}: {}", status_text(status)))
    }

    /// Like `json`, but hands a non-2xx status back so the caller can react to it.
    pub fn answer<T: DeserializeOwned>(
        &self,
        label: &str,
        base: &str,
        request: &Request,
    ) -> Result<Answer<T>, String> {
        if request.method() != Method::Get {
            return Err(format!("{label}: refusing a request that is not read-only"));
        }
        let response = self.http.get(&request.url(base))?;
        if !(200..300).contains(&response.status) {
            return Ok(Err(response.status));
        }
        serde_json::from_slice(&response.body)
            .map(Ok)
            .map_err(|error| format!("{label}: invalid response: {error}"))
    }

    /// Sends the JSON `body` of a write request; the caller reads the status and body.
    pub fn post(
        &self,
        label: &str,
        base: &str,
        request: &Request,
        body: &[u8],
    ) -> Result<Response, String> {
        if request.method() != Method::Post {
            return Err(format!("{label}: refusing to POST a read request"));
        }
        self.http.post(&request.url(base), body)
    }
}
