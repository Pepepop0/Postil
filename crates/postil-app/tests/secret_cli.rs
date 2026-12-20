use std::sync::Mutex;

use postil_app::secret_cli::{Invocation, SecretTarget, parse, set_secret};
use postil_host::ports::SecretStore;

#[derive(Default)]
struct Recorder(Mutex<Vec<(String, String, String)>>);

impl SecretStore for Recorder {
    fn get(&self, _: &str, _: &str) -> Result<String, String> {
        Err("unused".into())
    }
    fn set(&self, extension: &str, name: &str, value: &str) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .push((extension.into(), name.into(), value.into()));
        Ok(())
    }
    fn delete(&self, _: &str, _: &str) -> Result<(), String> {
        Err("unused".into())
    }
    fn exists(&self, _: &str, _: &str) -> Result<bool, String> {
        Err("unused".into())
    }
}

fn target(name: &str) -> SecretTarget<'_> {
    SecretTarget {
        extension: "ext",
        name,
    }
}

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn parses_secret_set_and_rejects_bad_arity() {
    assert_eq!(
        parse(&args(&["secret", "set", "ext", "token"])),
        Invocation::SecretSet {
            extension: "ext".into(),
            name: "token".into()
        }
    );
    for bad in [
        &["secret"][..],
        &["secret", "set", "ext"],
        &["secret", "set", "ext", "token", "extra"],
        &["secret", "get", "ext", "token"],
    ] {
        assert_eq!(parse(&args(bad)), Invocation::Usage, "{bad:?}");
    }
    assert_eq!(parse(&args(&[])), Invocation::Gui);
    assert_eq!(parse(&args(&["--whatever"])), Invocation::Gui);
}

#[test]
fn stores_stdin_without_one_trailing_newline() {
    let store = Recorder::default();
    set_secret(&store, target("token"), "me@x.org:abc\n\n".as_bytes()).unwrap();
    set_secret(&store, target("other"), "plain\r\n".as_bytes()).unwrap();

    let saved = store.0.lock().unwrap();
    assert_eq!(saved[0].2, "me@x.org:abc\n");
    assert_eq!(saved[1].2, "plain");
}

#[test]
fn empty_stdin_is_an_error() {
    let store = Recorder::default();
    assert!(set_secret(&store, target("token"), "\n".as_bytes()).is_err());
    assert!(store.0.lock().unwrap().is_empty());
}
