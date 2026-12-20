use std::sync::Arc;

use gpui::{AppContext, TestAppContext, VisualContext};
use postil_app::actions::OpenSettings;
use postil_app::settings::{Control, Page, RowEvent, RowInit, SettingRow};
use postil_app::theme::Density;
use postil_app::widgets::{DropdownEvent, SegmentedEvent, SwitchEvent, TextFieldEvent};
use postil_host::{Choice, SecretState, Setting, SettingKind};

use crate::fakes::MemorySecrets;
use crate::support::{
    FIXTURE, collect, config_text, open_settings, row, settle, show_fixture_page, text_field,
};

fn submit(
    field: &gpui::Entity<postil_app::widgets::TextField>,
    cx: &mut gpui::VisualTestContext,
    text: &str,
) {
    let text = text.to_owned();
    field.update(cx, |field, cx| {
        field.set_text(&text, cx);
        cx.emit(TextFieldEvent::Submitted(text.clone()));
    });
    cx.run_until_parked();
}

#[gpui::test]
fn text_commit_calls_the_host_and_refreshes_status(cx: &mut TestAppContext) {
    let (env, cx) = open_settings(cx, Arc::default());
    let page = show_fixture_page(&env, cx);
    let before = env
        .hub
        .read_with(cx, |hub, _| hub.cards[0].last_good.clone());
    let url = row(&page, cx, "base_url");
    submit(&text_field(&url, cx), cx, "https://example.test");

    assert!(config_text(&env).contains("base_url = \"https://example.test\""));
    // The app's own copy of the extension is refreshed and the extension told, not reloaded.
    settle(cx, |cx| {
        env.hub.read_with(cx, |hub, _| {
            let entry = hub.registry.entry(FIXTURE).unwrap();
            let config = &entry.extension.as_ref().unwrap().config;
            config
                .iter()
                .any(|f| f.name == "base_url" && f.value == "https://example.test")
        })
    });
    url.read_with(cx, |row, _| {
        assert_eq!(row.committed(), "https://example.test");
        assert_eq!(row.error(), None);
    });
    settle(cx, |cx| {
        let card = env
            .hub
            .read_with(cx, |hub, _| hub.cards[0].last_good.clone());
        card.is_some() && before.is_some()
    });
}

#[gpui::test]
fn secret_mask_with_replace_and_clear(cx: &mut TestAppContext) {
    let (env, cx) = open_settings(cx, Arc::default());
    let page = show_fixture_page(&env, cx);
    let token = row(&page, cx, "token");
    token.read_with(cx, |row, _| match row.control() {
        Control::Secret(secret) => assert_eq!(secret.state, SecretState::Missing),
        _ => panic!("the token is a secret"),
    });

    submit(&text_field(&token, cx), cx, "s3cret");
    assert_eq!(
        env.secrets.stored(FIXTURE, "token").as_deref(),
        Some("s3cret")
    );
    assert!(
        !config_text(&env).contains("s3cret"),
        "secrets never reach a file"
    );
    token.read_with(cx, |row, _| match row.control() {
        Control::Secret(secret) => {
            assert_eq!(secret.state, SecretState::Saved);
            assert!(!secret.editing);
        }
        _ => unreachable!(),
    });

    token.update_in(cx, |row, window, cx| row.begin_replace(window, cx));
    token.read_with(cx, |row, _| match row.control() {
        Control::Secret(secret) => assert!(secret.editing),
        _ => unreachable!(),
    });
    token.update(cx, |row, cx| row.clear_secret(cx));
    cx.run_until_parked();
    assert_eq!(env.secrets.stored(FIXTURE, "token"), None);
    token.read_with(cx, |row, _| match row.control() {
        Control::Secret(secret) => assert_eq!(secret.state, SecretState::Missing),
        _ => unreachable!(),
    });
}

#[gpui::test]
fn secret_unavailable_disables_the_field(cx: &mut TestAppContext) {
    let secrets = Arc::new(MemorySecrets::unreachable("no keyring"));
    let (env, cx) = open_settings(cx, secrets.clone());
    let page = show_fixture_page(&env, cx);
    let token = row(&page, cx, "token");

    assert!(token.read_with(cx, |row, _| row.is_disabled()));
    submit(&text_field(&token, cx), cx, "typed anyway");
    assert_eq!(secrets.stored(FIXTURE, "token"), None);
    assert!(
        token.read_with(cx, |row, _| row.error().is_none()),
        "nothing was attempted"
    );
}

#[gpui::test]
fn select_segmented_and_toggle_commit_immediately(cx: &mut TestAppContext) {
    let (env, cx) = open_settings(cx, Arc::default());
    let page = show_fixture_page(&env, cx);

    let flag = row(&page, cx, "flag");
    let Control::Toggle(switch) = flag.read_with(cx, |r, _| match r.control() {
        Control::Toggle(s) => Control::Toggle(s.clone()),
        _ => panic!("flag is a toggle"),
    }) else {
        unreachable!()
    };
    switch.update(cx, |_, cx| cx.emit(SwitchEvent::Toggled(true)));
    cx.run_until_parked();
    assert!(config_text(&env).contains("flag = \"true\""));

    let mode = row(&page, cx, "mode");
    let segmented = mode.read_with(cx, |r, _| match r.control() {
        Control::Segmented(s) => s.clone(),
        _ => panic!("mode is segmented"),
    });
    segmented.update(cx, |_, cx| cx.emit(SegmentedEvent::Selected("slow".into())));
    cx.run_until_parked();
    assert!(config_text(&env).contains("mode = \"slow\""));
}

fn setting(kind: SettingKind) -> Setting {
    Setting {
        key: "k".to_owned(),
        label: "K".to_owned(),
        description: String::new(),
        kind,
        default_value: None,
    }
}

fn choice(value: &str) -> Choice {
    Choice {
        value: value.to_owned(),
        label: value.to_uppercase(),
    }
}

#[gpui::test]
fn select_and_multiselect_rows_commit_their_value(cx: &mut TestAppContext) {
    let (_env, cx) = open_settings(cx, Arc::default());
    let options = || vec![choice("a"), choice("b"), choice("c")];
    let build = |cx: &mut gpui::VisualTestContext, kind, value: &str| {
        let init = RowInit {
            setting: setting(kind),
            value: value.to_owned(),
            secret: None,
        };
        cx.update(|window, cx| cx.new(|cx| SettingRow::new(init, window, cx)))
    };

    let select = build(cx, SettingKind::Select(options()), "a");
    let commits = collect(cx, &select);
    let Control::Select(dropdown) = select.read_with(cx, |r, _| match r.control() {
        Control::Select(d) => Control::Select(d.clone()),
        _ => panic!("select"),
    }) else {
        unreachable!()
    };
    dropdown.update(cx, |_, cx| cx.emit(DropdownEvent::Selected("c".into())));
    assert_eq!(
        *commits.borrow(),
        [RowEvent::Commit {
            key: "k".into(),
            value: "c".into()
        }]
    );

    let multi = build(cx, SettingKind::Multiselect(options()), "a");
    let commits = collect(cx, &multi);
    let picker = multi.read_with(cx, |r, _| match r.control() {
        Control::Multi(m) => m.picker.clone(),
        _ => panic!("multi"),
    });
    picker.update(cx, |_, cx| cx.emit(DropdownEvent::Selected("c".into())));
    assert_eq!(
        *commits.borrow(),
        [RowEvent::Commit {
            key: "k".into(),
            value: "a,c".into()
        }],
        "added in the order of the options"
    );
}

#[gpui::test]
fn action_shows_the_notice_line(cx: &mut TestAppContext) {
    let (env, cx) = open_settings(cx, Arc::default());
    let page = show_fixture_page(&env, cx);
    let ping = row(&page, cx, "ping");

    ping.update(cx, |row, cx| row.press(cx));
    settle(cx, |cx| {
        ping.read_with(cx, |row, _| row.result() == Some("pong"))
    });
}

#[gpui::test]
fn invalid_value_shows_the_error_and_keeps_the_text(cx: &mut TestAppContext) {
    let (env, cx) = open_settings(cx, Arc::default());
    let page = show_fixture_page(&env, cx);
    // A config file the host cannot edit: the commit is refused.
    let file = env
        .home
        .paths()
        .extensions
        .join(FIXTURE)
        .join("config.toml");
    std::fs::write(&file, "base_url = [").unwrap();

    let url = row(&page, cx, "base_url");
    let field = text_field(&url, cx);
    submit(&field, cx, "https://typed.test");

    assert_eq!(
        field.read_with(cx, |f, _| f.text().to_owned()),
        "https://typed.test"
    );
    let error = url.read_with(cx, |row, _| row.error().map(str::to_owned));
    assert!(
        error.as_deref().is_some_and(|e| e.contains("config.toml")),
        "{error:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "base_url = [",
        "nothing was written"
    );

    // A refused toggle goes back to the stored value.
    let flag = row(&page, cx, "flag");
    let switch = flag.read_with(cx, |r, _| match r.control() {
        Control::Toggle(s) => s.clone(),
        _ => panic!("toggle"),
    });
    switch.update(cx, |s, cx| {
        s.set_on(true, cx);
        cx.emit(SwitchEvent::Toggled(true));
    });
    cx.run_until_parked();
    assert!(!switch.read_with(cx, |s, _| s.is_on()));
    assert!(flag.read_with(cx, |r, _| r.error().is_some()));
}

// The tests of the dialog around the pages (navigation, Geral, jumps, shortcut).
include!("dialog_pages.rs");
