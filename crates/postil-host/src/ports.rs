//! Outbound ports the host depends on, with the production adapters.

use std::io::Read;
use std::process::Command;
use std::time::Duration;

use url::Url;

pub const HTTP_TIMEOUT: Duration = Duration::from_secs(10);
pub const MAX_RESPONSE_BYTES: u64 = 5 * 1024 * 1024;

pub struct HttpRequest {
    pub url: Url,
    pub headers: Vec<(String, String)>,
}

pub struct HttpResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

pub const MAX_POST_BYTES: usize = 1024 * 1024;

/// Performs requests without following redirects. Implementations enforce timeout and size limits.
pub trait Transport: Send + Sync {
    fn get(&self, request: HttpRequest) -> Result<HttpResponse, String>;

    /// POSTs a JSON body. The host has already checked the path and the body size.
    fn post(&self, request: HttpRequest, body: Vec<u8>) -> Result<HttpResponse, String>;
}

/// Shows desktop notifications.
pub trait Notifier: Send + Sync {
    fn notify(&self, title: &str, body: &str) -> Result<(), String>;
}

pub trait SecretStore: Send + Sync {
    fn get(&self, extension: &str, name: &str) -> Result<String, String>;
    fn set(&self, extension: &str, name: &str, value: &str) -> Result<(), String>;
    /// Removes the secret; a secret that is already absent is not an error.
    fn delete(&self, extension: &str, name: &str) -> Result<(), String>;
    /// Whether a secret is stored. `Err` means the store itself cannot be reached.
    fn exists(&self, extension: &str, name: &str) -> Result<bool, String>;
}

pub trait UrlOpener: Send + Sync {
    fn open(&self, url: &Url) -> Result<(), String>;
}

pub struct UreqTransport {
    agent: ureq::Agent,
}

impl UreqTransport {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .max_redirects(0)
            .timeout_global(Some(HTTP_TIMEOUT))
            .http_status_as_error(false)
            .build()
            .into();
        Self { agent }
    }
}

impl Default for UreqTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for UreqTransport {
    fn get(&self, request: HttpRequest) -> Result<HttpResponse, String> {
        let mut builder = self.agent.get(request.url.as_str());
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }
        read_response(builder.call())
    }

    fn post(&self, request: HttpRequest, body: Vec<u8>) -> Result<HttpResponse, String> {
        let mut builder = self.agent.post(request.url.as_str());
        for (name, value) in &request.headers {
            builder = builder.header(name, value);
        }
        read_response(builder.send(&body[..]))
    }
}

fn read_response(
    result: Result<ureq::http::Response<ureq::Body>, ureq::Error>,
) -> Result<HttpResponse, String> {
    let mut response = result.map_err(|e| format!("request failed: {e}"))?;
    let status = response.status().as_u16();
    let mut body = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|e| format!("reading response failed: {e}"))?;
    if body.len() as u64 > MAX_RESPONSE_BYTES {
        return Err("response exceeds 5 MiB".to_owned());
    }
    Ok(HttpResponse { status, body })
}

/// `notify-send`, started without a shell.
pub struct NotifySend;

const NOTIFY_WAIT: Duration = Duration::from_secs(3);
const NOTIFY_POLL: Duration = Duration::from_millis(20);

impl Notifier for NotifySend {
    /// Waits briefly for the exit status: without a notification daemon `notify-send` fails
    /// and the guest must learn that the message was not shown.
    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        let mut child = Command::new("notify-send")
            .args(["--app-name=Postil", "--", title, body])
            .spawn()
            .map_err(|e| format!("cannot launch notify-send: {e}"))?;
        let deadline = std::time::Instant::now() + NOTIFY_WAIT;
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(status)) => return Err(format!("notify-send failed: {status}")),
                Ok(None) if std::time::Instant::now() < deadline => {
                    std::thread::sleep(NOTIFY_POLL);
                }
                Ok(None) => {
                    std::thread::spawn(move || child.wait());
                    return Err("notify-send did not finish in time".to_owned());
                }
                Err(e) => return Err(format!("cannot wait for notify-send: {e}")),
            }
        }
    }
}

/// Secret Service (libsecret / gnome-keyring / KWallet) through the `keyring` crate.
pub struct KeyringSecrets;

const KEYRING_SERVICE: &str = "postil";

impl KeyringSecrets {
    fn entry(extension: &str, name: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(KEYRING_SERVICE, &format!("{extension}/{name}"))
            .map_err(|e| format!("keyring unavailable: {e}"))
    }
}

impl SecretStore for KeyringSecrets {
    fn get(&self, extension: &str, name: &str) -> Result<String, String> {
        Self::entry(extension, name)?
            .get_password()
            .map_err(|e| format!("keyring: cannot read secret '{name}': {e}"))
    }

    fn set(&self, extension: &str, name: &str, value: &str) -> Result<(), String> {
        Self::entry(extension, name)?
            .set_password(value)
            .map_err(|e| format!("keyring: cannot store secret '{name}': {e}"))
    }

    fn delete(&self, extension: &str, name: &str) -> Result<(), String> {
        match Self::entry(extension, name)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("keyring: cannot delete secret '{name}': {e}")),
        }
    }

    fn exists(&self, extension: &str, name: &str) -> Result<bool, String> {
        match Self::entry(extension, name)?.get_password() {
            Ok(_) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(e) => Err(format!("keyring: cannot read secret '{name}': {e}")),
        }
    }
}

pub struct XdgOpener;

impl UrlOpener for XdgOpener {
    fn open(&self, url: &Url) -> Result<(), String> {
        let mut child = Command::new("xdg-open")
            .arg(url.as_str())
            .spawn()
            .map_err(|e| format!("cannot launch xdg-open: {e}"))?;
        // Reap the child so it does not linger as a zombie.
        std::thread::spawn(move || child.wait());
        Ok(())
    }
}
