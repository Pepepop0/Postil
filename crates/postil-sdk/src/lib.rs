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

/// A card holding a single text component.
pub fn text_card(title: &str, text: impl Into<String>) -> Card {
    Card {
        title: title.to_owned(),
        body: vec![Component::Text(text.into())],
        buttons: Vec::new(),
    }
}
