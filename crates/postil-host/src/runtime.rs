//! Engine, extension loading and per-extension instances.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::Duration;

use wasmtime::component::{Component, HasSelf, Linker, ResourceTable};
use wasmtime::{Config, Engine, Store, StoreLimitsBuilder, UpdateDeadline};
use wasmtime_wasi::WasiCtx;

use crate::bindings::{self, Event, Field};
use crate::config::{self, FilesRoot, read_config};
use crate::files::FileReader;
use crate::instance::Instance;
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
        let resolved = config::resolve(&manifest, &config);
        Ok(Extension {
            manifest,
            config,
            component,
            policy: resolved.policy,
            files: resolved.files,
            dir: dir.to_owned(),
            host: self.clone(),
        })
    }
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

/// A validated extension: manifest, user config and compiled component.
#[derive(Clone)]
pub struct Extension {
    pub manifest: Manifest,
    pub config: Vec<Field>,
    component: Component,
    policy: Arc<HttpPolicy>,
    files: FilesRoot,
    dir: PathBuf,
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
        Ok(Instance::new(store, bindings))
    }

    /// Read-only access to the extension's files root, for the UI (images).
    pub fn file_reader(&self) -> Option<FileReader> {
        match &self.files {
            Some(Ok(root)) => Some(FileReader::new(root.clone())),
            _ => None,
        }
    }

    /// Re-reads `config.toml` and re-resolves everything derived from it. Running instances
    /// keep their old policies until [`Instance::apply_config`](crate::Instance) is called.
    pub(crate) fn reload_config(&mut self) -> Result<(), String> {
        let config = read_config(&self.dir)?;
        let resolved = config::resolve(&self.manifest, &config);
        self.config = config;
        self.policy = resolved.policy;
        self.files = resolved.files;
        Ok(())
    }

    pub(crate) fn resolved(&self) -> config::Resolved {
        config::Resolved {
            policy: self.policy.clone(),
            files: self.files.clone(),
        }
    }

    pub(crate) fn ports(&self) -> &Ports {
        &self.host.shared.ports
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// The `init` event with the config as it is on disk now; an unreadable file falls back
    /// to the config loaded last, so the extension still starts.
    pub fn init_event(&self) -> Event {
        let offset = chrono::Local::now().offset().local_minus_utc();
        let mut fields = read_config(&self.dir).unwrap_or_else(|_| self.config.clone());
        fields.push(Field {
            name: "host.utc_offset_secs".to_owned(),
            value: offset.to_string(),
        });
        Event::Init(fields)
    }
}
