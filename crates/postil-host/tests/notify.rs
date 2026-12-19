//! `notify`: capability-gated, text passed verbatim but capped and stripped of control characters.

mod common;

use common::{FakeSecrets, fakes, run_action};

#[test]
fn passes_text_verbatim_and_caps_length() {
    let fakes = fakes(FakeSecrets::default());
    let long = "t".repeat(300);
    let config = format!("title = \"{long}\"\ntext = \"-rf $(touch x)\\u0007\\n ok\"\n");
    run_action(&fakes, &config, "notify").expect("notify is declared by the fixture");
    let shown = fakes.notifier.shown.lock().unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].0.chars().count(), 200);
    assert_eq!(
        shown[0].1, "-rf $(touch x) ok",
        "no shell expansion, controls removed"
    );
}

#[test]
fn denied_without_capability() {
    let fakes = fakes(FakeSecrets::default());
    let dir = tempfile::tempdir().unwrap();
    let ext_dir = postil_host::testing::install_extension(
        dir.path(),
        "fixture",
        "title = \"a\"\ntext = \"b\"\n",
    );
    let manifest = std::fs::read_to_string(ext_dir.join("manifest.toml")).unwrap();
    std::fs::write(
        ext_dir.join("manifest.toml"),
        manifest.replace(", \"notify\"", ""),
    )
    .unwrap();
    let host = common::host(
        fakes.ports.clone(),
        &dir.path().join("data"),
        std::time::Duration::from_secs(5),
    );
    let extension = host.load(&ext_dir).unwrap();
    let mut instance = extension.instantiate().unwrap();
    instance.update(extension.init_event()).unwrap();
    let error = instance
        .update(postil_host::Event::Action("notify".into()))
        .expect_err("no capability");
    assert!(
        error.message().contains("not declared"),
        "{}",
        error.message()
    );
    assert!(fakes.notifier.shown.lock().unwrap().is_empty());
}
