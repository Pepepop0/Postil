//! Per-instance host state: implements the WIT `host` imports behind capability checks.

use std::sync::Arc;
use std::time::{Duration, Instant};

use url::Url;
use wasmtime::StoreLimits;
use wasmtime::component::ResourceTable;
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

use crate::bindings::{Field, host};
use crate::files::FileRoot;
use crate::manifest::Capability;
use crate::policy::HttpPolicy;
use crate::ports::{HttpRequest, MAX_POST_BYTES, Notifier, SecretStore, Transport, UrlOpener};
use crate::storage::Storage;

/// Adapters the host uses to reach the outside world.
#[derive(Clone)]
pub struct Ports {
    pub transport: Arc<dyn Transport>,
    pub secrets: Arc<dyn SecretStore>,
    pub opener: Arc<dyn UrlOpener>,
    pub notifier: Arc<dyn Notifier>,
}

const MAX_NOTIFY_TITLE: usize = 200;
const MAX_NOTIFY_BODY: usize = 1000;

/// Tracks how long the guest itself has been running in the current call.
/// Time spent inside host functions (network, disk) is excluded from the budget.
pub struct CallClock {
    budget: Duration,
    started: Instant,
    host_time: Duration,
}

impl CallClock {
    pub fn new(budget: Duration) -> Self {
        Self {
            budget,
            started: Instant::now(),
            host_time: Duration::ZERO,
        }
    }

    pub fn restart(&mut self) {
        self.started = Instant::now();
        self.host_time = Duration::ZERO;
    }

    pub fn guest_time(&self) -> Duration {
        self.started.elapsed().saturating_sub(self.host_time)
    }

    pub fn budget(&self) -> Duration {
        self.budget
    }
}

pub struct HostState {
    pub(crate) extension: String,
    pub(crate) capabilities: Vec<Capability>,
    pub(crate) policy: Arc<HttpPolicy>,
    pub(crate) storage: Storage,
    pub(crate) files: Option<Result<Arc<FileRoot>, String>>,
    pub(crate) ports: Ports,
    pub(crate) wasi: WasiCtx,
    pub(crate) table: ResourceTable,
    pub(crate) clock: CallClock,
    pub(crate) limits: StoreLimits,
}

impl WasiView for HostState {
    fn ctx(&mut self) -> WasiCtxView<'_> {
        WasiCtxView {
            ctx: &mut self.wasi,
            table: &mut self.table,
        }
    }
}

impl HostState {
    fn timed<T>(&mut self, call: impl FnOnce(&Self) -> T) -> T {
        let started = Instant::now();
        let result = call(self);
        self.clock.host_time += started.elapsed();
        result
    }

    fn files(&self) -> Result<&FileRoot, String> {
        self.require(Capability::Files)?;
        match &self.files {
            Some(Ok(root)) => Ok(root),
            Some(Err(message)) => Err(message.clone()),
            None => Err("no files root configured".to_owned()),
        }
    }

    fn require(&self, capability: Capability) -> Result<(), String> {
        if self.capabilities.contains(&capability) {
            return Ok(());
        }
        Err(format!(
            "capability {capability:?} was not declared in the manifest"
        ))
    }

    fn fetch(&self, raw_url: &str, headers: Vec<Field>) -> Result<host::HttpResponse, String> {
        self.require(Capability::Http)?;
        let (url, rule) = self.policy.authorize(raw_url)?;
        let mut out = Vec::with_capacity(headers.len() + 1);
        for header in headers {
            rule.check_guest_header(&header.name)?;
            out.push((header.name, header.value));
        }
        if let Some(name) = &rule.secret {
            let secret = self.ports.secrets.get(&self.extension, name)?;
            out.extend(rule.auth_header(&secret));
        }
        let response = self
            .ports
            .transport
            .get(HttpRequest { url, headers: out })?;
        checked(response)
    }

    fn post(
        &self,
        raw_url: &str,
        headers: Vec<Field>,
        body: Vec<u8>,
    ) -> Result<host::HttpResponse, String> {
        self.require(Capability::Http)?;
        let (url, rule) = self.policy.authorize_write(raw_url)?;
        if body.len() > MAX_POST_BYTES {
            return Err("request body exceeds 1 MiB".to_owned());
        }
        let mut out = Vec::with_capacity(headers.len() + 2);
        for header in headers {
            rule.check_guest_header(&header.name)?;
            out.push((header.name, header.value));
        }
        if !out
            .iter()
            .any(|(name, value)| name.eq_ignore_ascii_case("content-type") && is_json(value))
        {
            return Err("writes need 'content-type: application/json'".to_owned());
        }
        if let Some(name) = &rule.secret {
            let secret = self.ports.secrets.get(&self.extension, name)?;
            out.extend(rule.auth_header(&secret));
        }
        let response = self
            .ports
            .transport
            .post(HttpRequest { url, headers: out }, body)?;
        checked(response)
    }

    fn show_notification(&self, title: &str, body: &str) -> Result<(), String> {
        self.require(Capability::Notify)?;
        let title = clean(title, MAX_NOTIFY_TITLE);
        let body = clean(body, MAX_NOTIFY_BODY);
        self.ports.notifier.notify(&title, &body)
    }
}

fn is_json(content_type: &str) -> bool {
    content_type
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("application/json"))
}

/// Drops control characters (keeps newlines) and truncates to `max` characters.
fn clean(text: &str, max: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(max)
        .collect()
}

fn checked(response: crate::ports::HttpResponse) -> Result<host::HttpResponse, String> {
    if (300..400).contains(&response.status) {
        return Err(format!(
            "redirect (status {}) is not followed",
            response.status
        ));
    }
    Ok(host::HttpResponse {
        status: response.status,
        body: response.body,
    })
}

impl crate::bindings::postil::ext::types::Host for HostState {}

impl host::Host for HostState {
    fn http_get(&mut self, url: String, headers: Vec<Field>) -> Result<host::HttpResponse, String> {
        self.timed(|state| state.fetch(&url, headers))
    }

    fn http_post(
        &mut self,
        url: String,
        headers: Vec<Field>,
        body: Vec<u8>,
    ) -> Result<host::HttpResponse, String> {
        self.timed(|state| state.post(&url, headers, body))
    }

    fn notify(&mut self, title: String, body: String) -> Result<(), String> {
        self.timed(|state| state.show_notification(&title, &body))
    }

    fn storage_read(&mut self, name: String) -> Result<Option<Vec<u8>>, String> {
        self.timed(|state| {
            state.require(Capability::Storage)?;
            state.storage.read(&name)
        })
    }

    fn storage_write(&mut self, name: String, data: Vec<u8>) -> Result<(), String> {
        self.timed(|state| {
            state.require(Capability::Storage)?;
            state.storage.write(&name, &data)
        })
    }

    fn files_list(&mut self, dir: String) -> Result<Vec<host::FileEntry>, String> {
        self.timed(|state| {
            let entries = state.files()?.list(&dir)?;
            Ok(entries
                .into_iter()
                .map(|e| host::FileEntry {
                    name: e.name,
                    is_dir: e.is_dir,
                    modified: e.modified,
                    size: e.size,
                })
                .collect())
        })
    }

    fn files_read(&mut self, path: String) -> Result<Option<Vec<u8>>, String> {
        self.timed(|state| state.files()?.read(&path))
    }

    fn files_write(&mut self, path: String, data: Vec<u8>) -> Result<(), String> {
        self.timed(|state| state.files()?.write(&path, &data))
    }

    fn files_delete(&mut self, path: String) -> Result<(), String> {
        self.timed(|state| state.files()?.delete(&path))
    }

    fn files_rename(&mut self, from: String, to: String) -> Result<(), String> {
        self.timed(|state| state.files()?.rename(&from, &to))
    }

    fn files_mkdir(&mut self, path: String) -> Result<(), String> {
        self.timed(|state| state.files()?.mkdir(&path))
    }

    fn open_url(&mut self, url: String) -> Result<(), String> {
        self.timed(|state| {
            state.require(Capability::OpenUrl)?;
            let url = Url::parse(&url).map_err(|e| format!("invalid url: {e}"))?;
            if !matches!(url.scheme(), "http" | "https") {
                return Err(format!("scheme '{}' is not allowed", url.scheme()));
            }
            state.ports.opener.open(&url)
        })
    }
}
