//! Guest-side SDK: typed contract (`wit/ext.wit`) plus small helpers for extension authors.

#[doc(hidden)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "extension",
        path: "wit",
        pub_export_macro: true,
        default_bindings_module: "postil_sdk::bindings",
    });
}

pub use bindings::postil::ext::host;
pub use bindings::postil::ext::types::*;
pub use bindings::{Guest, export};

/// Looks up a config value passed in the `init` event.
pub fn config_value<'a>(config: &'a [Field], key: &str) -> Option<&'a str> {
    config
        .iter()
        .find(|field| field.name == key)
        .map(|field| field.value.as_str())
}

/// A settings page with no sections, for extensions that have nothing to configure yet.
pub fn empty_settings() -> SettingsSpec {
    SettingsSpec {
        status: None,
        sections: Vec::new(),
    }
}

/// A card holding a single text component.
pub fn text_card(title: &str, text: impl Into<String>) -> Card {
    Card {
        title: title.to_owned(),
        body: vec![Component::Text(text.into())],
        buttons: Vec::new(),
        shortcuts: Vec::new(),
        refresh_secs: None,
        notice: None,
        side_panel: None,
        detail: Vec::new(),
    }
}

/// Percent-encodes everything except RFC 3986 unreserved characters (for URL query values).
pub fn percent_encode(text: &str) -> String {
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
