//! The only network port. It offers GET and nothing else, so this crate cannot write to Jira.

use postil_sdk::host;

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait Http {
    fn get(&self, url: &str) -> Result<Response, String>;
}

pub struct HostHttp;

impl Http for HostHttp {
    fn get(&self, url: &str) -> Result<Response, String> {
        let response = host::http_get(url, &[])?;
        Ok(Response {
            status: response.status,
            body: response.body,
        })
    }
}
