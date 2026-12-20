mod common;

use std::fs;
use std::time::Duration;

use common::{FakeSecrets, card_text, fakes, host, run_action};
use postil_host::testing::{install_extension, install_extension_as};
use postil_host::{CallError, Command, Event};

const API_CONFIG: &str =
    "base_url = \"https://api.example.com\"\nurl = \"https://api.example.com/v1\"\n";

#[test]
fn loads_valid_and_skips_invalid_extensions() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("extensions");
    install_extension(&root, "fixture", "");
    fs::create_dir_all(root.join("no-manifest")).unwrap();
    let mismatch = install_extension_as(&root, "fixture", "wrong-folder", "");
    fs::write(
        mismatch.join("manifest.toml"),
        "id = \"other\"\ntitle = \"x\"\ndescription = \"d\"\nversion = \"1\"\nsdk = 4\n",
    )
    .unwrap();
    let bad_sdk = install_extension_as(&root, "fixture", "bad-sdk", "");
    fs::write(
        bad_sdk.join("manifest.toml"),
        "id = \"bad-sdk\"\ntitle = \"x\"\nsdk = 1\n",
    )
    .unwrap();
    let corrupt = install_extension_as(&root, "fixture", "corrupt", "");
    fs::write(corrupt.join("corrupt.wasm"), b"not wasm").unwrap();

    let host = host(
        fakes(FakeSecrets::default()).ports,
        &dir.path().join("data"),
        Duration::from_secs(5),
    );
    let results = host.scan(&root).unwrap();

    let ok: Vec<_> = results
        .iter()
        .filter_map(|r| r.as_ref().ok())
        .map(|e| e.manifest.id.as_str())
        .collect();
    assert_eq!(ok, ["fixture"]);
    let failed: Vec<_> = results
        .iter()
        .filter_map(|r| r.as_ref().err())
        .map(|e| e.id.as_str())
        .collect();
    assert_eq!(
        failed,
        ["bad-sdk", "corrupt", "no-manifest", "wrong-folder"]
    );
}

#[test]
fn scan_creates_missing_extensions_folder() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("does/not/exist");
    let host = host(
        fakes(FakeSecrets::default()).ports,
        dir.path(),
        Duration::from_secs(5),
    );
    assert!(host.scan(&root).unwrap().is_empty());
    assert!(root.is_dir());
}

#[test]
fn rejects_http_to_undeclared_host() {
    let fakes = fakes(FakeSecrets::default());
    let config = "base_url = \"https://api.example.com\"\nurl = \"https://evil.example.org/x\"\n";
    let error = run_action(&fakes, config, "http").unwrap_err();
    assert!(error.message().contains("not allowed"), "{error:?}");
    assert!(fakes.transport.requests.lock().unwrap().is_empty());
}

#[test]
fn rejects_non_https_and_redirects() {
    let fakes = fakes(FakeSecrets::default());
    let plain = "base_url = \"https://api.example.com\"\nurl = \"http://api.example.com/x\"\n";
    let error = run_action(&fakes, plain, "http").unwrap_err();
    assert!(error.message().contains("https"), "{error:?}");

    *fakes.transport.status.lock().unwrap() = 302;
    let error = run_action(&fakes, API_CONFIG, "http").unwrap_err();
    assert!(error.message().contains("redirect"), "{error:?}");
}

#[test]
fn injects_secret_without_exposing_it() {
    let fakes = fakes(FakeSecrets::default());
    let card = run_action(&fakes, API_CONFIG, "http").unwrap();
    let requests = fakes.transport.requests.lock().unwrap();
    assert_eq!(
        requests[0].1,
        [("Authorization".to_owned(), "Bearer s3cr3t".to_owned())]
    );
    assert_eq!(card_text(&card), "200 payload");

    let error = run_action(&fakes, API_CONFIG, "http-with-authorization").unwrap_err();
    assert!(error.message().contains("not allowed"), "{error:?}");
}

#[test]
fn open_url_accepts_only_http_https() {
    let fakes = fakes(FakeSecrets::default());
    for bad in ["file:///etc/passwd", "javascript:alert(1)", "ftp://x.com/a"] {
        let error = run_action(&fakes, &format!("url = \"{bad}\""), "open").unwrap_err();
        assert!(matches!(error, CallError::Failed(_)), "{bad}: {error:?}");
    }
    assert!(fakes.opener.opened.lock().unwrap().is_empty());
    run_action(&fakes, "url = \"https://example.com/p\"", "open").unwrap();
    assert_eq!(
        *fakes.opener.opened.lock().unwrap(),
        ["https://example.com/p"]
    );
}

#[test]
fn storage_round_trips_and_rejects_bad_names() {
    let fakes = fakes(FakeSecrets::default());
    let error = run_action(&fakes, "name = \"../escape\"", "write").unwrap_err();
    assert!(
        error.message().contains("invalid storage name"),
        "{error:?}"
    );
    let card = run_action(&fakes, "name = \"a.txt\"", "read").unwrap();
    assert!(
        card_text(&card).contains("None"),
        "fresh storage must be empty"
    );
}

#[test]
fn extension_trap_and_timeout_become_error_card() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("extensions");
    let a_dir = install_extension_as(&root, "fixture", "fixture-a", "");
    let b_dir = install_extension_as(&root, "fixture", "fixture-b", "");
    let host = host(
        fakes(FakeSecrets::default()).ports,
        &dir.path().join("data"),
        Duration::from_millis(500),
    );
    let (tx, rx) = async_channel::unbounded();
    let a = host.load(&a_dir).unwrap().start(tx.clone());
    let b = host.load(&b_dir).unwrap().start(tx);
    let next = |id: &str| loop {
        let update = rx.recv_blocking().unwrap();
        if update.extension == id {
            return update.result;
        }
    };
    assert!(
        next("fixture-a").is_ok() && next("fixture-b").is_ok(),
        "init must succeed"
    );

    a.send(Command::Event(Event::Action("panic".into())));
    assert!(next("fixture-a").unwrap_err().contains("trapped"));
    b.send(Command::Event(Event::Refresh));
    assert!(
        next("fixture-b").is_ok(),
        "other extensions must keep running"
    );

    a.send(Command::Reload);
    assert!(next("fixture-a").is_ok(), "reload must recover");
    a.send(Command::Event(Event::Action("loop".into())));
    assert!(
        next("fixture-a").unwrap_err().contains("trapped"),
        "timeout must interrupt the loop"
    );
    b.send(Command::Event(Event::Refresh));
    assert!(next("fixture-b").is_ok());
}

#[test]
fn slow_host_calls_do_not_consume_the_guest_budget() {
    use std::sync::Arc;

    use postil_host::Ports;
    use postil_host::ports::{HttpRequest, HttpResponse, Transport};

    struct SlowTransport;
    impl Transport for SlowTransport {
        fn get(&self, _request: HttpRequest) -> Result<HttpResponse, String> {
            std::thread::sleep(Duration::from_millis(1200));
            Ok(HttpResponse {
                status: 200,
                body: b"late".to_vec(),
            })
        }

        fn post(&self, _request: HttpRequest, _body: Vec<u8>) -> Result<HttpResponse, String> {
            Err("unused".to_owned())
        }
    }

    let base = fakes(FakeSecrets::default());
    let ports = Ports {
        transport: Arc::new(SlowTransport),
        ..base.ports.clone()
    };
    let dir = tempfile::tempdir().unwrap();
    let ext_dir = install_extension(&dir.path().join("extensions"), "fixture", API_CONFIG);
    let host = host(ports, &dir.path().join("data"), Duration::from_millis(300));
    let extension = host.load(&ext_dir).unwrap();
    let mut instance = extension.instantiate().unwrap();
    instance
        .update(Event::Init(extension.config.clone()))
        .unwrap();

    let card = instance
        .update(Event::Action("http".into()))
        .expect("network time must not trap");
    assert_eq!(card_text(&card), "200 late");
}
