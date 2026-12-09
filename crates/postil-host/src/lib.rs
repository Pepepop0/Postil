//! Postil host: loads WASM extensions and brokers their access to the outside world.

mod bindings;
pub mod files;
pub mod manifest;
mod policy;
pub mod ports;
mod runtime;
mod state;
mod storage;
#[cfg(feature = "testing")]
pub mod testing;
mod worker;

pub use bindings::{
    Asset, Button, Card, Component, Drop, DropPosition, Event, Field, FormSpec, InputSpec,
    InputStyle, Item, ItemsSpec, MarkdownDoc, Metric, Shortcut,
};
pub use files::FileReader;
pub use runtime::{CallError, Extension, Host, Instance, Limits, LoadError, LoadResult};
pub use state::Ports;
pub use worker::{Command, Update, Worker};

impl Ports {
    /// Real adapters: ureq transport, Secret Service keyring and `xdg-open`.
    pub fn production() -> Self {
        use std::sync::Arc;
        Self {
            transport: Arc::new(ports::UreqTransport::new()),
            secrets: Arc::new(ports::KeyringSecrets),
            opener: Arc::new(ports::XdgOpener),
        }
    }
}
