//! The extensions the hub knows: the ones found on disk, which of them are active, and what
//! Settings shows about them.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use async_channel::Sender;
use postil_host::manifest::{DEFAULT_ICON, Manifest};
use postil_host::{Extension, Host, LoadResult, SettingsSpec, Update};

use super::card::CardState;
use super::notifier::NotificationsFlag;
use crate::grid::Placement;
use crate::paths::Paths;
use crate::state::{AppPrefs, Preset};

const MANIFEST_FILE: &str = "manifest.toml";

/// An extension folder. Only active extensions are loaded (compiled and started).
pub struct Entry {
    pub id: String,
    pub manifest: Result<Manifest, String>,
    /// Why the extension could not be loaded when it was activated.
    pub load_error: Option<String>,
    /// The loaded copy while the extension is active; commits go through it.
    pub extension: Option<Extension>,
    /// What the extension answered to the last settings request.
    pub spec: Option<Result<SettingsSpec, String>>,
}

impl Entry {
    pub fn title(&self) -> &str {
        self.manifest.as_ref().map_or(&self.id, |m| &m.title)
    }

    pub fn description(&self) -> &str {
        self.manifest.as_ref().map_or("", |m| &m.description)
    }

    pub fn icon(&self) -> &str {
        self.manifest.as_ref().map_or(DEFAULT_ICON, |m| &m.icon)
    }

    pub fn version(&self) -> &str {
        self.manifest.as_ref().map_or("", |m| &m.version)
    }
}

/// What to load an extension with, off the UI thread.
pub struct Loader {
    host: Host,
    dir: PathBuf,
}

impl Loader {
    pub fn load(&self) -> LoadResult {
        self.host.load(&self.dir)
    }
}

/// The settings action the user pressed last, and what each action answered.
#[derive(Default)]
pub struct ActionLog {
    pending: Option<(String, String)>,
    results: HashMap<(String, String), String>,
}

pub struct Registry {
    pub entries: Vec<Entry>,
    /// Ids of the extensions the user activated, in activation order.
    pub active: Vec<String>,
    /// Active ids that are invalid or have no folder.
    pub missing: Vec<String>,
    /// Ids listed more than once in `extensions.toml`.
    pub duplicated: Vec<String>,
    /// Slots of the inactive extensions, kept in `layout.toml` with `hidden = true`.
    pub hidden: Vec<Placement>,
    /// Unreadable state files that were set aside; shown in Settings.
    pub warnings: Vec<String>,
    pub prefs: AppPrefs,
    /// The `notifications` preference as the notifier of the extensions reads it.
    pub notifications: NotificationsFlag,
    pub presets: Vec<Preset>,
    actions: ActionLog,
    /// Ids being loaded in the background by an activation.
    pub loading: Vec<String>,
    host: Option<Host>,
    updates: Sender<Update>,
    paths: Option<Paths>,
}

impl Registry {
    pub fn new(updates: Sender<Update>) -> Self {
        Self {
            entries: Vec::new(),
            active: Vec::new(),
            missing: Vec::new(),
            duplicated: Vec::new(),
            hidden: Vec::new(),
            warnings: Vec::new(),
            prefs: AppPrefs::default(),
            notifications: Arc::new(AtomicBool::new(true)),
            presets: crate::state::presets(),
            actions: ActionLog::default(),
            loading: Vec::new(),
            host: None,
            updates,
            paths: None,
        }
    }

    /// Ties the registry to the folders and the host it loads extensions with.
    pub fn attach(&mut self, host: Host, paths: Paths) {
        self.host = Some(host);
        self.paths = Some(paths);
    }

    pub fn paths(&self) -> Option<&Paths> {
        self.paths.as_ref()
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn entry_mut(&mut self, id: &str) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|entry| entry.id == id)
    }

    pub fn is_active(&self, id: &str) -> bool {
        self.active.iter().any(|active| active == id)
    }

    pub fn loader(&self, id: &str) -> Option<Loader> {
        let paths = self.paths.as_ref()?;
        Some(Loader {
            host: self.host.clone()?,
            dir: paths.extensions.join(id),
        })
    }

    /// Starts the worker of a loaded extension, or builds the error card of a failed one.
    pub fn run_card(&mut self, id: &str, result: LoadResult) -> CardState {
        let updates = self.updates.clone();
        let entry = self.entry_mut(id);
        match result {
            Ok(extension) => {
                let files = extension.file_reader();
                if let Some(entry) = entry {
                    entry.load_error = None;
                    entry.extension = Some(extension.clone());
                }
                CardState::running(extension.start(updates), files)
            }
            Err(error) => {
                if let Some(entry) = entry {
                    entry.load_error = Some(error.message.clone());
                    entry.extension = None;
                }
                CardState::load_failed(error)
            }
        }
    }

    /// Remembers the answer of the settings action pressed last, if `update` is it.
    pub fn note_update(&mut self, update: &Update) {
        let Some((id, action)) = self
            .actions
            .pending
            .take_if(|pending| pending.0 == update.extension)
        else {
            return;
        };
        let text = match &update.result {
            Ok(card) => card.notice.as_ref().map(|notice| notice.text.clone()),
            Err(message) => Some(message.clone()),
        };
        match text {
            Some(text) => {
                self.actions.results.insert((id, action), text);
            }
            // An update without an answer (a refresh): the answer is still to come.
            None => self.actions.pending = Some((id, action)),
        }
    }

    pub fn expect_action(&mut self, id: &str, action: &str) {
        self.actions
            .results
            .remove(&(id.to_owned(), action.to_owned()));
        self.actions.pending = Some((id.to_owned(), action.to_owned()));
    }

    pub fn action_result(&self, id: &str, action: &str) -> Option<&str> {
        let key = (id.to_owned(), action.to_owned());
        self.actions.results.get(&key).map(String::as_str)
    }
}

/// Reads the manifest of every folder under `root`, creating `root` when missing.
pub fn discover(root: &Path) -> Result<Vec<Entry>, String> {
    fs::create_dir_all(root).map_err(|e| format!("cannot create {}: {e}", root.display()))?;
    let listing = fs::read_dir(root).map_err(|e| format!("cannot read {}: {e}", root.display()))?;
    let mut dirs = Vec::new();
    for item in listing {
        let path = item
            .map_err(|e| format!("cannot read {}: {e}", root.display()))?
            .path();
        if path.is_dir() {
            dirs.push(path);
        }
    }
    dirs.sort();
    Ok(dirs.iter().map(|dir| entry_for(dir)).collect())
}

fn entry_for(dir: &Path) -> Entry {
    let id = dir
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Entry {
        manifest: read_manifest(dir, &id),
        id,
        load_error: None,
        extension: None,
        spec: None,
    }
}

fn read_manifest(dir: &Path, id: &str) -> Result<Manifest, String> {
    let text = fs::read_to_string(dir.join(MANIFEST_FILE))
        .map_err(|e| format!("cannot read {MANIFEST_FILE}: {e}"))?;
    let manifest = Manifest::parse(&text)?;
    if manifest.id != id {
        return Err(format!(
            "manifest id '{}' does not match folder '{id}'",
            manifest.id
        ));
    }
    Ok(manifest)
}
