//! Settings pages: schema, committing values, config changes without reload.

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::Engine as _;
use common::{FakeSecrets, Fakes, card_text, fakes, host};
use postil_host::testing::install_extension;
use postil_host::{Command, Event, Extension, SecretState, SettingsSpec, Update, Worker};

const OLD: &str = "https://old.example.com";
const NEW: &str = "https://new.example.com";

struct Env {
    fakes: Fakes,
    extension: Extension,
    worker: Worker,
    updates: async_channel::Receiver<Update>,
    config_path: PathBuf,
    _dir: tempfile::TempDir,
}

fn start(config: &str, secrets: FakeSecrets) -> Env {
    let fakes = fakes(secrets);
    let dir = tempfile::tempdir().unwrap();
    let ext_dir = install_extension(&dir.path().join("extensions"), "fixture", config);
    let host = host(
        fakes.ports.clone(),
        &dir.path().join("data"),
        Duration::from_secs(5),
    );
    let extension = host.load(&ext_dir).unwrap();
    let (sender, updates) = async_channel::unbounded();
    let worker = extension.clone().start(sender);
    let env = Env {
        fakes,
        extension,
        worker,
        updates,
        config_path: ext_dir.join("config.toml"),
        _dir: dir,
    };
    assert_eq!(card_text(&env.next().result.unwrap()), "hello");
    env
}

impl Env {
    fn next(&self) -> Update {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if let Ok(update) = self.updates.try_recv() {
                return update;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("no update within 10s");
    }

    fn quiet(&self) -> bool {
        std::thread::sleep(Duration::from_millis(300));
        self.updates.try_recv().is_err()
    }

    fn spec(&self) -> SettingsSpec {
        let (sender, answer) = async_channel::bounded(1);
        self.worker.send(Command::Settings(sender));
        answer.recv_blocking().unwrap().expect("settings")
    }

    fn action(&self, id: &str) -> Result<String, String> {
        self.worker
            .send(Command::Event(Event::Action(id.to_owned())));
        self.next().result.map(|card| card_text(&card))
    }

    /// Commits a value and waits for the `settings-changed` round trip.
    fn commit(&self, key: &str, value: &str) {
        self.extension
            .commit_setting(&self.spec(), key, value)
            .unwrap();
        self.worker.send(Command::ConfigChanged);
        assert_eq!(card_text(&self.next().result.unwrap()), "settings changed");
    }
}

mod settings {
    use super::*;

    #[test]
    fn schema_is_fetched_from_the_extension() {
        let env = start("", FakeSecrets::default());
        let spec = env.spec();
        let keys: Vec<_> = spec
            .sections
            .iter()
            .flat_map(|section| section.settings.iter().map(|s| s.key.as_str()))
            .collect();
        assert_eq!(keys, ["base_url", "token", "flag", "mode", "ping"]);
        assert!(env.quiet(), "fetching settings must not publish a card");
    }

    #[test]
    fn text_commit_writes_config_and_sends_changed_without_reload() {
        let env = start("", FakeSecrets::default());
        env.commit("base_url", NEW);
        let written = fs::read_to_string(&env.config_path).unwrap();
        assert!(
            written.contains(&format!("base_url = \"{NEW}\"")),
            "{written}"
        );
        // A reload would have published "hello" again before or after this.
        assert!(env.quiet(), "no extra card, so no re-init");
    }

    #[test]
    fn comments_and_unknown_keys_survive_write() {
        let original =
            "# my notes\nzeta = \"1\"\nflag = \"false\" # keep me\n\n[extra]\nk = \"v\"\n";
        let env = start(original, FakeSecrets::default());
        env.commit("flag", "true");
        env.commit("mode", "fast");
        let written = fs::read_to_string(&env.config_path).unwrap();
        assert!(
            written.starts_with("# my notes\nzeta = \"1\"\nflag = \"true\" # keep me\n"),
            "{written}"
        );
        assert!(written.contains("[extra]\nk = \"v\""), "{written}");
        assert!(written.contains("mode = \"fast\""), "{written}");
    }

    #[test]
    fn secret_goes_to_keyring_not_toml() {
        let env = start("", FakeSecrets::default());
        assert_eq!(env.extension.secret_state("token"), SecretState::Missing);
        env.extension
            .commit_setting(&env.spec(), "token", "hunter2")
            .unwrap();
        assert_eq!(env.extension.secret_state("token"), SecretState::Saved);
        let stored = env.fakes.secrets.stored.lock().unwrap().clone();
        assert_eq!(stored["fixture/token"], "hunter2");
        let config = fs::read_to_string(&env.config_path).unwrap();
        assert!(
            !config.contains("hunter2") && !config.contains("token"),
            "{config}"
        );

        env.extension
            .commit_setting(&env.spec(), "token", "")
            .unwrap();
        assert_eq!(env.extension.secret_state("token"), SecretState::Missing);
    }

    #[test]
    fn pasted_secret_loses_surrounding_whitespace() {
        let env = start("", FakeSecrets::default());
        env.extension
            .commit_setting(&env.spec(), "token", "  hunter2\r\n")
            .unwrap();
        let stored = env.fakes.secrets.stored.lock().unwrap().clone();
        assert_eq!(stored["fixture/token"], "hunter2");
        env.extension
            .commit_setting(&env.spec(), "token", " \n ")
            .unwrap();
        assert_eq!(env.extension.secret_state("token"), SecretState::Missing);
    }

    #[test]
    fn without_keyring_field_is_disabled() {
        let env = start("", FakeSecrets::unavailable());
        let state = env.extension.secret_state("token");
        assert!(
            matches!(&state, SecretState::Unavailable(m) if m.contains("locked")),
            "{state:?}"
        );
        let error = env.extension.commit_setting(&env.spec(), "token", "x");
        assert!(error.is_err());
    }

    #[test]
    fn action_sends_event_and_shows_notice() {
        let env = start("", FakeSecrets::default());
        env.worker
            .send(Command::Event(Event::SettingsAction("ping".to_owned())));
        let card = env.next().result.unwrap();
        assert_eq!(card.notice.unwrap().text, "pong");
    }

    #[test]
    fn invalid_values_are_rejected_and_not_written() {
        let original = "flag = \"false\"\n";
        let env = start(original, FakeSecrets::default());
        let spec = env.spec();
        let attempts = [
            ("flag", "yes"),
            ("mode", "medium"),
            ("ping", "x"),
            ("missing", "x"),
        ];
        for (key, value) in attempts {
            let result = env.extension.commit_setting(&spec, key, value);
            assert!(result.is_err(), "{key}={value}");
        }
        assert_eq!(fs::read_to_string(&env.config_path).unwrap(), original);
        assert!(env.fakes.secrets.stored.lock().unwrap().is_empty());
    }

    #[test]
    fn base_url_change_takes_effect_without_reload() {
        let config = format!(
            "base_url = \"{OLD}\"\nold_url = \"{OLD}/v1\"\nnew_url = \"{NEW}/v1\"\n\
             post_url = \"{NEW}/v1/items/1\"\ncontent_type = \"application/json\"\nbody = \"{{}}\"\n"
        );
        let env = start(&config, FakeSecrets::default());
        assert_eq!(env.action("http-at:old_url").unwrap(), "200");
        assert!(
            env.action("http-at:new_url")
                .unwrap_err()
                .contains("not allowed")
        );
        assert!(env.action("post").unwrap_err().contains("not allowed"));

        env.commit("base_url", NEW);

        assert_eq!(env.action("http-at:new_url").unwrap(), "200");
        assert_eq!(env.action("post").unwrap(), "201");
        assert!(
            env.action("http-at:old_url")
                .unwrap_err()
                .contains("not allowed")
        );
        let requests = env.fakes.transport.requests.lock().unwrap();
        assert_eq!(
            requests.len(),
            2,
            "the refused request never reached the transport"
        );
    }

    #[test]
    fn basic_auth_uses_user_from_config() {
        let fakes = fakes(FakeSecrets::default());
        let dir = tempfile::tempdir().unwrap();
        let config = "base_url = \"https://api.example.com\"\nemail = \"me@x.com\"\n\
                      url = \"https://api.example.com/v1\"\n";
        let ext_dir = install_extension(&dir.path().join("extensions"), "fixture", config);
        let manifest = fs::read_to_string(ext_dir.join("manifest.toml")).unwrap();
        let basic = manifest.replace(
            "auth = \"bearer\"",
            "auth = \"basic\"\nuser_config = \"email\"",
        );
        assert_ne!(basic, manifest);
        fs::write(ext_dir.join("manifest.toml"), basic).unwrap();
        fakes.ports.secrets.set("fixture", "token", "tok").unwrap();
        let host = host(fakes.ports.clone(), dir.path(), Duration::from_secs(5));
        let extension = host.load(&ext_dir).unwrap();
        let mut instance = extension.instantiate().unwrap();
        instance.update(extension.init_event()).unwrap();
        instance.update(Event::Action("http".to_owned())).unwrap();

        let expected = base64::engine::general_purpose::STANDARD.encode("me@x.com:tok");
        let requests = fakes.transport.requests.lock().unwrap();
        assert_eq!(
            requests[0].1,
            [("Authorization".to_owned(), format!("Basic {expected}"))]
        );
    }
}
