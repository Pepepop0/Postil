//! `http-post`: the only write path, gated by the manifest's `write_paths`.

mod common;

use common::{FakeSecrets, fakes, run_action};
use postil_host::CallError;
use postil_host::testing::install_extension;

fn config(post_url: &str, content_type: &str) -> String {
    format!(
        "base_url = \"https://api.example.com\"\npost_url = \"{post_url}\"\n\
         content_type = \"{content_type}\"\nbody = \"{{}}\"\n"
    )
}

fn failure(result: Result<postil_host::Card, CallError>) -> String {
    result.expect_err("the call must fail").message().to_owned()
}

#[test]
fn post_allows_only_matching_path() {
    let fakes = fakes(FakeSecrets::default());
    let ok = config("https://api.example.com/v1/items/42", "application/json");
    let card = run_action(&fakes, &ok, "post").expect("allowed path");
    assert_eq!(common::card_text(&card), "201");
    let posts = fakes.transport.posts.lock().unwrap();
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].0, "https://api.example.com/v1/items/42");
    assert_eq!(posts[0].2, b"{}");
    assert!(
        posts[0]
            .1
            .iter()
            .any(|(name, value)| name == "Authorization" && value == "Bearer s3cr3t"),
        "the host injects the credentials: {:?}",
        posts[0].1
    );
    drop(posts);

    for bad in [
        "/v1/other",
        "/v1/items",
        "/v1/items/42/extra",
        "/v1/items/42?x=1",
    ] {
        let url = format!("https://api.example.com{bad}");
        let message = failure(run_action(
            &fakes,
            &config(&url, "application/json"),
            "post",
        ));
        assert!(
            message.contains("not allowed") || message.contains("query"),
            "{bad}: {message}"
        );
    }
    assert_eq!(
        fakes.transport.posts.lock().unwrap().len(),
        1,
        "no extra request left the host"
    );
}

#[test]
fn post_denied_without_write_paths() {
    let fakes = fakes(FakeSecrets::default());
    let dir = tempfile::tempdir().unwrap();
    let ext_dir = install_extension(dir.path(), "fixture", "");
    let manifest = std::fs::read_to_string(ext_dir.join("manifest.toml")).unwrap();
    let stripped: String = manifest
        .lines()
        .filter(|line| !line.starts_with("write_paths"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(ext_dir.join("manifest.toml"), stripped).unwrap();
    std::fs::write(
        ext_dir.join("config.toml"),
        config("https://api.example.com/v1/items/42", "application/json"),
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
    let result = instance.update(postil_host::Event::Action("post".into()));
    assert!(failure(result).contains("not allowed"));
    assert!(fakes.transport.posts.lock().unwrap().is_empty());
}

#[test]
fn post_rejects_non_json_and_oversize_body() {
    let fakes = fakes(FakeSecrets::default());
    let url = "https://api.example.com/v1/items/42";
    let text = failure(run_action(&fakes, &config(url, "text/plain"), "post"));
    assert!(text.contains("application/json"), "{text}");
    let big = failure(run_action(
        &fakes,
        &config(url, "application/json"),
        "post-oversize",
    ));
    assert!(big.contains("1 MiB"), "{big}");
    assert!(fakes.transport.posts.lock().unwrap().is_empty());
}

#[test]
fn post_with_charset_content_type_is_accepted() {
    let fakes = fakes(FakeSecrets::default());
    let url = "https://api.example.com/v1/items/42";
    let result = run_action(
        &fakes,
        &config(url, "Application/JSON; charset=utf-8"),
        "post",
    );
    assert!(result.is_ok(), "{:?}", result.err());
}

#[test]
fn post_redirect_is_error() {
    let fakes = fakes(FakeSecrets::default());
    *fakes.transport.status.lock().unwrap() = 307;
    let url = "https://api.example.com/v1/items/42";
    let message = failure(run_action(&fakes, &config(url, "application/json"), "post"));
    assert!(message.contains("redirect"), "{message}");
}

#[test]
fn post_works_with_host_config_rule() {
    let fakes = fakes(FakeSecrets::default());
    let custom = "base_url = \"https://api.example.com:8443\"\ncontent_type = \"application/json\"\nbody = \"{}\"\n";
    let on_port = format!("{custom}post_url = \"https://api.example.com:8443/v1/items/1\"\n");
    assert!(run_action(&fakes, &on_port, "post").is_ok());
    let wrong_port = format!("{custom}post_url = \"https://api.example.com/v1/items/1\"\n");
    assert!(failure(run_action(&fakes, &wrong_port, "post")).contains("not allowed"));
}
