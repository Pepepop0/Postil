//! The only place that decides which URLs the UI may open.

use gpui::App;
use url::Url;

/// `Some` only for well-formed http and https URLs.
pub fn openable(raw: &str) -> Option<Url> {
    let url = Url::parse(raw).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(url)
}

pub fn open_link(raw: &str, cx: &App) {
    if let Some(url) = openable(raw) {
        cx.open_url(url.as_str());
    }
}
