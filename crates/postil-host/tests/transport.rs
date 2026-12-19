//! The production transport against a local plain-HTTP server (the https-only rule lives in the policy).

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

use postil_host::ports::{HttpRequest, Transport, UreqTransport};
use url::Url;

/// Serves one connection with `response`, returning the raw request text it saw.
fn serve_once(response: Vec<u8>) -> (Url, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!("http://{}/x", listener.local_addr().unwrap())).unwrap();
    let (seen, request) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut buffer = [0u8; 4096];
        let read = stream.read(&mut buffer).unwrap();
        let _ = seen.send(String::from_utf8_lossy(&buffer[..read]).into_owned());
        let _ = stream.write_all(&response);
    });
    (url, request)
}

#[test]
fn does_not_follow_redirects() {
    let redirect = b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:9/elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let (url, _) = serve_once(redirect.to_vec());
    let response = UreqTransport::new()
        .get(HttpRequest {
            url,
            headers: Vec::new(),
        })
        .unwrap();
    assert_eq!(response.status, 302);
}

#[test]
fn sends_given_headers_and_returns_error_statuses() {
    let (url, request) = serve_once(
        b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 2\r\nConnection: close\r\n\r\nno".to_vec(),
    );
    let headers = vec![("Authorization".to_owned(), "Bearer abc".to_owned())];
    let response = UreqTransport::new()
        .get(HttpRequest { url, headers })
        .unwrap();
    assert_eq!(
        (response.status, response.body.as_slice()),
        (401, b"no".as_slice())
    );
    let raw = request.recv().unwrap().to_ascii_lowercase();
    assert!(raw.contains("authorization: bearer abc"), "{raw}");
}

#[test]
fn rejects_oversized_body() {
    let size = 6 * 1024 * 1024;
    let mut response =
        format!("HTTP/1.1 200 OK\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n")
            .into_bytes();
    response.resize(response.len() + size, b'a');
    let (url, _) = serve_once(response);
    let error = UreqTransport::new()
        .get(HttpRequest {
            url,
            headers: Vec::new(),
        })
        .err()
        .expect("must fail");
    assert!(error.contains("5 MiB"), "{error}");
}

/// Like `serve_once`, but keeps reading until the whole request body arrived.
fn serve_post_once(response: Vec<u8>) -> (Url, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = Url::parse(&format!("http://{}/x", listener.local_addr().unwrap())).unwrap();
    let (seen, request) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut raw = Vec::new();
        let mut buffer = [0u8; 1024];
        loop {
            let read = stream.read(&mut buffer).unwrap();
            raw.extend_from_slice(&buffer[..read]);
            let text = String::from_utf8_lossy(&raw).into_owned();
            let complete = text.split_once("\r\n\r\n").is_some_and(|(head, body)| {
                let length = head
                    .to_ascii_lowercase()
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: ").map(str::to_owned))
                    .and_then(|value| value.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                body.len() >= length
            });
            if read == 0 || complete {
                break;
            }
        }
        let _ = seen.send(String::from_utf8_lossy(&raw).into_owned());
        let _ = stream.write_all(&response);
    });
    (url, request)
}

#[test]
fn posts_the_body_and_does_not_follow_redirects() {
    let (url, request) = serve_post_once(
        b"HTTP/1.1 307 Temporary Redirect\r\nLocation: http://127.0.0.1:9/elsewhere\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            .to_vec(),
    );
    let headers = vec![("Content-Type".to_owned(), "application/json".to_owned())];
    let response = UreqTransport::new()
        .post(HttpRequest { url, headers }, br#"{"a":1}"#.to_vec())
        .unwrap();
    assert_eq!(response.status, 307);
    let raw = request.recv().unwrap();
    assert!(raw.starts_with("POST /x"), "{raw}");
    assert!(raw.ends_with(r#"{"a":1}"#), "{raw}");
}
