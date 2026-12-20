//! Postil host: loads WASM extensions and brokers their access to the outside world.

mod bindings;
mod config;
pub mod files;
mod instance;
pub mod manifest;
mod policy;
pub mod ports;
mod runtime;
mod settings;
mod state;
mod storage;
#[cfg(feature = "testing")]
pub mod testing;
mod worker;

pub use bindings::{
    ActionSpec, Asset, Bar, BarsSpec, Button, Card, Checkbox, Choice, ColorStyle, Component, Drop,
    DropPosition, Event, Field, FormSpec, InputSpec, InputStyle, Item, ItemsSpec, MarkdownDoc,
    Metric, Node, Notice, Section, Setting, SettingKind, SettingsSpec, Shortcut, SidePanel,
    SizeClass, Status, StatusState,
};
pub use files::FileReader;
pub use instance::Instance;
pub use runtime::{CallError, Extension, Host, Limits, LoadError, LoadResult};
pub use settings::SecretState;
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
            notifier: Arc::new(ports::NotifySend),
        }
    }
}
