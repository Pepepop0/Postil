//! Per-instance host state: implements the WIT `host` imports behind capability checks.

use std::sync::Arc;

use url::Url;
use wasmtime::component::ResourceTable;
use wasmtime_wasi::{WasiCtx, WasiCtxView, WasiView};

use crate::bindings::{Field, host};
use crate::manifest::Capability;
use crate::policy::HttpPolicy;
use crate::ports::{HttpRequest, SecretStore, Transport, UrlOpener};
use crate::storage::Storage;

/// Adapters the host uses to reach the outside world.
#[derive(Clone)]
pub struct Ports {
    pub transport: Arc<dyn Transport>,
    pub secrets: Arc<dyn SecretStore>,
    pub opener: Arc<dyn UrlOpener>,
}

pub struct HostState {
    pub(crate) extension: String,
    pub(crate) capabilities: Vec<Capability>,
    pub(crate) policy: Arc<HttpPolicy>,
    pub(crate) storage: Storage,
    pub(crate) ports: Ports,
    pub(crate) wasi: WasiCtx,
    pub(crate) table: ResourceTable,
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
}

impl crate::bindings::postil::ext::types::Host for HostState {}

impl host::Host for HostState {
    fn http_get(&mut self, url: String, headers: Vec<Field>) -> Result<host::HttpResponse, String> {
        self.fetch(&url, headers)
    }

    fn storage_read(&mut self, name: String) -> Result<Option<Vec<u8>>, String> {
        self.require(Capability::Storage)?;
        self.storage.read(&name)
    }

    fn storage_write(&mut self, name: String, data: Vec<u8>) -> Result<(), String> {
        self.require(Capability::Storage)?;
        self.storage.write(&name, &data)
    }

    fn open_url(&mut self, url: String) -> Result<(), String> {
        self.require(Capability::OpenUrl)?;
        let url = Url::parse(&url).map_err(|e| format!("invalid url: {e}"))?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(format!("scheme '{}' is not allowed", url.scheme()));
        }
        self.ports.opener.open(&url)
    }
}
