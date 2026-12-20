//! What Settings says about each extension: its status and the data of its row.

use gpui::Rgba;
use postil_host::StatusState;

use crate::app::{Entry, Hub};
use crate::theme;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusKind {
    Ready,
    NeedsConfig,
    Error,
    Incompatible,
    Missing,
    Inactive,
    Loading,
}

impl StatusKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "pronta",
            Self::NeedsConfig => "falta configurar",
            Self::Error => "erro",
            Self::Incompatible => "incompatível",
            Self::Missing => "ausente",
            Self::Inactive => "desativada",
            Self::Loading => "carregando",
        }
    }

    pub fn color(self) -> Rgba {
        match self {
            Self::Ready => theme::ok(),
            Self::NeedsConfig => theme::warn(),
            Self::Error | Self::Incompatible | Self::Missing => theme::err(),
            Self::Inactive | Self::Loading => theme::text_4(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtStatus {
    pub kind: StatusKind,
    /// The extension's own message, or why it failed to load.
    pub message: Option<String>,
}

impl ExtStatus {
    fn of(kind: StatusKind) -> Self {
        Self {
            kind,
            message: None,
        }
    }

    fn with(kind: StatusKind, message: &str) -> Self {
        let message = Some(message.to_owned()).filter(|m| !m.is_empty());
        Self { kind, message }
    }
}

/// The status of an installed extension. `card_error` is what its card currently shows.
pub fn status_of(entry: &Entry, active: bool, card_error: Option<&str>) -> ExtStatus {
    if let Err(message) = &entry.manifest {
        let incompatible = message.starts_with("unsupported sdk");
        let kind = if incompatible {
            StatusKind::Incompatible
        } else {
            StatusKind::Error
        };
        return ExtStatus::with(kind, message);
    }
    if !active {
        return ExtStatus::of(StatusKind::Inactive);
    }
    if let Some(message) = entry.load_error.as_deref().or(card_error) {
        return ExtStatus::with(StatusKind::Error, message);
    }
    match &entry.spec {
        None => ExtStatus::of(StatusKind::Loading),
        Some(Err(message)) => ExtStatus::with(StatusKind::Error, message),
        Some(Ok(spec)) => match &spec.status {
            None => ExtStatus::of(StatusKind::Ready),
            Some(status) => ExtStatus::with(state_kind(status.state), &status.message),
        },
    }
}

fn state_kind(state: StatusState) -> StatusKind {
    match state {
        StatusState::Ready => StatusKind::Ready,
        StatusState::NeedsConfig => StatusKind::NeedsConfig,
        StatusState::Error => StatusKind::Error,
    }
}

/// One line of Settings › Extensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtRow {
    pub id: String,
    pub title: String,
    pub description: String,
    pub icon: String,
    pub status: ExtStatus,
    pub active: bool,
    /// The extension is installed: it has a page and a switch that can turn it on.
    pub installed: bool,
}

/// The installed extensions, then the ids `extensions.toml` lists that cannot be used.
pub fn extension_rows(hub: &Hub) -> Vec<ExtRow> {
    let registry = &hub.registry;
    let mut rows: Vec<ExtRow> = registry
        .entries
        .iter()
        .map(|entry| {
            let active = registry.is_active(&entry.id);
            let card_error = hub.cards.iter().find(|c| c.id == entry.id);
            let card_error = card_error.and_then(|card| card.error.as_deref());
            ExtRow {
                id: entry.id.clone(),
                title: entry.title().to_owned(),
                description: entry.description().to_owned(),
                icon: entry.icon().to_owned(),
                status: status_of(entry, active, card_error),
                active,
                installed: true,
            }
        })
        .collect();
    let missing = registry.missing.iter().map(|id| {
        unusable(
            id,
            "Não há extensão com este nome na pasta de extensões",
            true,
        )
    });
    let repeated = registry.duplicated.iter().map(|id| {
        unusable(
            id,
            "Listada mais de uma vez em extensions.toml; só a primeira vale",
            false,
        )
    });
    rows.extend(missing.chain(repeated));
    rows
}

fn unusable(id: &str, why: &str, active: bool) -> ExtRow {
    ExtRow {
        id: id.to_owned(),
        title: id.to_owned(),
        description: why.to_owned(),
        icon: String::new(),
        status: ExtStatus::of(StatusKind::Missing),
        active,
        installed: false,
    }
}
