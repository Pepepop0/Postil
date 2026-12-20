use std::sync::Arc;

use gpui::TestAppContext;
use postil_app::state;

use crate::fakes::{Home, MemorySecrets, open_hub};

fn active(
    hub: &gpui::Entity<postil_app::app::Hub>,
    cx: &mut gpui::VisualTestContext,
) -> Vec<String> {
    hub.read_with(cx, |hub, _| hub.registry.active.clone())
}

#[gpui::test]
fn activate_listed_extensions(cx: &mut TestAppContext) {
    let listed: Vec<String> = state::presets()
        .into_iter()
        .find(|preset| preset.id == "dev")
        .unwrap()
        .extensions;
    assert_eq!(listed, ["notes", "tasks", "jira", "gitlab"]);

    // Only three of the four are installed, plus one the preset does not list.
    let home = Home::new();
    for id in ["notes", "tasks", "jira", "other"] {
        home.install_manifest_only(id);
    }
    let (hub, cx) = open_hub(cx, home.paths(), Arc::default());
    hub.update(cx, |hub, cx| hub.apply_preset("dev", cx));
    cx.run_until_parked();
    assert_eq!(active(&hub, cx), ["notes", "tasks", "jira"]);
    assert_eq!(hub.read_with(cx, |hub, _| hub.cards.len()), 3);

    // The personal preset on top adds nothing that is already active.
    hub.update(cx, |hub, cx| hub.apply_preset("personal", cx));
    cx.run_until_parked();
    assert_eq!(active(&hub, cx), ["notes", "tasks", "jira"]);
}

#[gpui::test]
fn personal_preset_skips_what_is_not_installed(cx: &mut TestAppContext) {
    let home = Home::new();
    home.install_manifest_only("tasks");
    let (hub, cx) = open_hub(cx, home.paths(), Arc::new(MemorySecrets::default()));
    hub.update(cx, |hub, cx| hub.apply_preset("personal", cx));
    cx.run_until_parked();
    assert_eq!(active(&hub, cx), ["tasks"]);
    let saved = home.read_config_file("extensions.toml").unwrap();
    assert!(
        saved.contains("tasks") && !saved.contains("notes"),
        "{saved}"
    );
}
