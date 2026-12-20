mod common;

use common::{FakeSecrets, fakes, run_action};

#[test]
fn unavailable_keyring_becomes_error_card() {
    let fakes = fakes(FakeSecrets::unavailable());
    let config = "base_url = \"https://api.example.com\"\nurl = \"https://api.example.com/v1\"\n";
    let error = run_action(&fakes, config, "http").unwrap_err();
    assert!(error.message().contains("keyring unavailable"), "{error:?}");
    assert!(
        fakes.transport.requests.lock().unwrap().is_empty(),
        "no request without credentials"
    );
}
