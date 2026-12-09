//! Engine, extension loading and per-extension instances.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::Duration;

use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store, StoreLimitsBuilder, UpdateDeadline};
use wasmtime_wasi::WasiCtx;

use crate::bindings::{self, Card, Event, Field};
use crate::files::{FileReader, FileRoot};
use crate::manifest::Manifest;
use crate::policy::HttpPolicy;
use crate::state::{CallClock, HostState, Ports};
use crate::storage::Storage;

const EPOCH_TICK: Duration = Duration::from_millis(100);
const MAX_GUEST_MEMORY: usize = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Upper bound of guest run time for one call; time inside host functions is not counted.
    pub call_timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            call_timeout: Duration::from_secs(5),
        }
    }
}

pub(crate) struct Shared {
    engine: Engine,
    linker: Linker<HostState>,
    ports: Ports,
    data_root: PathBuf,
    limits: Limits,
}

/// Owns the WASM engine. Cheap to clone.
#[derive(Clone)]
pub struct Host {
    shared: Arc<Shared>,
}

#[derive(Debug, Clone)]
pub struct LoadError {
    pub id: String,
    pub message: String,
}

pub type LoadResult = Result<Extension, LoadError>;

/// A call into an extension failed: it trapped (instance unusable) or returned an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    Trap(String),
    Failed(String),
}

impl CallError {
    pub fn message(&self) -> &str {
        match self {
            Self::Trap(message) | Self::Failed(message) => message,
        }
    }
}

impl Host {
    pub fn new(ports: Ports, data_root: PathBuf, limits: Limits) -> Result<Self, String> {
        let mut config = Config::new();
        config.epoch_interruption(true);
        let engine =
            Engine::new(&config).map_err(|e| format!("cannot start wasm engine: {e:#}"))?;
        let mut linker = Linker::new(&engine);
        wasmtime_wasi::p2::add_to_linker_sync(&mut linker).map_err(|e| format!("{e:#}"))?;
        bindings::Extension::add_to_linker::<HostState, HasSelf<HostState>>(&mut linker, |state| {
            state
        })
        .map_err(|e| format!("{e:#}"))?;
        let shared = Arc::new(Shared {
            engine,
            linker,
            ports,
            data_root,
            limits,
        });
        spawn_epoch_ticker(Arc::downgrade(&shared));
        Ok(Self { shared })
    }

    /// Loads every extension folder under `root`, creating the folder if missing.
    /// One broken extension never prevents the others from loading.
    pub fn scan(&self, root: &Path) -> Result<Vec<LoadResult>, String> {
        fs::create_dir_all(root).map_err(|e| format!("cannot create {}: {e}", root.display()))?;
        let entries =
            fs::read_dir(root).map_err(|e| format!("cannot read {}: {e}", root.display()))?;
        let mut dirs = Vec::new();
        for entry in entries {
            let path = entry
                .map_err(|e| format!("cannot read {}: {e}", root.display()))?
                .path();
            if path.is_dir() {
                dirs.push(path);
            }
        }
        dirs.sort();
        Ok(dirs.iter().map(|dir| self.load(dir)).collect())
    }

    pub fn load(&self, dir: &Path) -> LoadResult {
        let id = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.load_inner(dir, &id)
            .map_err(|message| LoadError { id, message })
    }

    fn load_inner(&self, dir: &Path, id: &str) -> Result<Extension, String> {
        let text = fs::read_to_string(dir.join("manifest.toml"))
            .map_err(|e| format!("cannot read manifest.toml: {e}"))?;
        let manifest = Manifest::parse(&text)?;
        if manifest.id != id {
            return Err(format!(
                "manifest id '{}' does not match folder '{id}'",
                manifest.id
            ));
        }
        let wasm = fs::read(dir.join(format!("{id}.wasm")))
            .map_err(|e| format!("cannot read {id}.wasm: {e}"))?;
        let component = Component::new(&self.shared.engine, wasm)
            .map_err(|e| format!("invalid wasm component: {e:#}"))?;
        let config = read_config(dir)?;
        let pairs: Vec<(String, String)> = config
            .iter()
            .map(|f| (f.name.clone(), f.value.clone()))
            .collect();
        let policy = Arc::new(HttpPolicy::resolve(&manifest.http, &pairs));
        let files = resolve_files_root(&manifest, &config).map(|root| root.map(Arc::new));
        Ok(Extension {
            manifest,
            config,
            component,
            policy,
            files,
            host: self.clone(),
        })
    }
}

/// Resolves the `[files]` root: the config value, with a leading `~/` expanded.
/// A missing or unusable root is kept as an error so each call can report it.
fn resolve_files_root(manifest: &Manifest, config: &[Field]) -> Option<Result<FileRoot, String>> {
    let rule = manifest.files.as_ref()?;
    let value = config
        .iter()
        .find(|f| f.name == rule.root_config)
        .map(|f| f.value.as_str());
    let Some(value) = value else {
        return Some(Err(format!("config key '{}' is missing", rule.root_config)));
    };
    let path = match value.strip_prefix("~/") {
        Some(rest) => match dirs::home_dir() {
            Some(home) => home.join(rest),
            None => return Some(Err("cannot determine the home folder".to_owned())),
        },
        None => PathBuf::from(value),
    };
    if !path.is_absolute() {
        return Some(Err(format!(
            "'{}' must be an absolute path",
            rule.root_config
        )));
    }
    Some(FileRoot::new(&path))
}

fn spawn_epoch_ticker(shared: Weak<Shared>) {
    thread::Builder::new()
        .name("postil-epoch".into())
        .spawn(move || {
            while let Some(shared) = shared.upgrade() {
                shared.engine.increment_epoch();
                drop(shared);
                thread::sleep(EPOCH_TICK);
            }
        })
        .expect("failed to spawn epoch thread");
}

fn read_config(dir: &Path) -> Result<Vec<Field>, String> {
    let path = dir.join("config.toml");
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read config.toml: {e}")),
    };
    let table: toml::Table = text
        .parse()
        .map_err(|e| format!("invalid config.toml: {e}"))?;
    let field = |(name, value): (String, toml::Value)| Field {
        name,
        value: match value {
            toml::Value::String(text) => text,
            other => other.to_string(),
        },
    };
    Ok(table.into_iter().map(field).collect())
}

/// A validated extension: manifest, user config and compiled component.
#[derive(Clone)]
pub struct Extension {
    pub manifest: Manifest,
    pub config: Vec<Field>,
    component: Component,
    policy: Arc<HttpPolicy>,
    files: Option<Result<Arc<FileRoot>, String>>,
    host: Host,
}

impl Extension {
    pub fn instantiate(&self) -> Result<Instance, String> {
        let shared = &self.host.shared;
        let state = HostState {
            extension: self.manifest.id.clone(),
            capabilities: self.manifest.capabilities.clone(),
            policy: self.policy.clone(),
            storage: Storage::new(shared.data_root.join(&self.manifest.id)),
            files: self.files.clone(),
            ports: shared.ports.clone(),
            wasi: WasiCtx::builder().build(),
            table: ResourceTable::new(),
            clock: CallClock::new(shared.limits.call_timeout),
            limits: StoreLimitsBuilder::new()
                .memory_size(MAX_GUEST_MEMORY)
                .build(),
        };
        let mut store = Store::new(&shared.engine, state);
        store.limiter(|state| &mut state.limits);
        store.epoch_deadline_callback(|context| {
            let clock = &context.data().clock;
            if clock.guest_time() > clock.budget() {
                return Err(wasmtime::format_err!(
                    "call exceeded {:?} of guest time",
                    clock.budget()
                ));
            }
            Ok(UpdateDeadline::Continue(1))
        });
        store.set_epoch_deadline(1);
        let bindings =
            bindings::Extension::instantiate(&mut store, &self.component, &shared.linker)
                .map_err(|e| format!("cannot instantiate extension: {e:#}"))?;
        Ok(Instance { store, bindings })
    }

    /// Read-only access to the extension's files root, for the UI (images).
    pub fn file_reader(&self) -> Option<FileReader> {
        match &self.files {
            Some(Ok(root)) => Some(FileReader::new(root.clone())),
            _ => None,
        }
    }

    pub fn init_event(&self) -> Event {
        let offset = chrono::Local::now().offset().local_minus_utc();
        let mut fields = self.config.clone();
        fields.push(Field {
            name: "host.utc_offset_secs".to_owned(),
            value: offset.to_string(),
        });
        Event::Init(fields)
    }
}

pub struct Instance {
    store: Store<HostState>,
    bindings: bindings::Extension,
}

impl Instance {
    pub fn update(&mut self, event: Event) -> Result<Card, CallError> {
        self.store.data_mut().clock.restart();
        self.store.set_epoch_deadline(1);
        match self.bindings.call_update(&mut self.store, &event) {
            Ok(Ok(card)) => Ok(card),
            Ok(Err(message)) => Err(CallError::Failed(message)),
            Err(trap) => Err(CallError::Trap(format!("extension trapped: {trap:#}"))),
        }
    }
}
