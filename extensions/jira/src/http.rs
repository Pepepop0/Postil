//! The only network port: GET, plus a JSON POST that `Client` lets through for the worklog
//! endpoint alone (the host enforces the same rule with the manifest's `write_paths`).

use postil_sdk::{Field, host};

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

pub trait Http {
    fn get(&self, url: &str) -> Result<Response, String>;
    fn post(&self, url: &str, body: &[u8]) -> Result<Response, String>;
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

    fn post(&self, url: &str, body: &[u8]) -> Result<Response, String> {
        let headers = [Field {
            name: "Content-Type".to_owned(),
            value: "application/json".to_owned(),
        }];
        let response = host::http_post(url, &headers, body)?;
        Ok(Response {
            status: response.status,
            body: response.body,
        })
    }
}
