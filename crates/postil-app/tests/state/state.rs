use std::sync::Arc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use postil_app::app::Hub;
use postil_app::grid::{DEFAULT_H, DEFAULT_W, Rect, load_layout};
use postil_app::theme::Density;

use crate::fakes::{Home, MemorySecrets, open_hub};

fn rect(x: u32, y: u32) -> Rect {
    Rect {
        x,
        y,
        w: DEFAULT_W,
        h: DEFAULT_H,
    }
}

fn open<'a>(cx: &'a mut TestAppContext, home: &Home) -> (Entity<Hub>, &'a mut VisualTestContext) {
    open_hub(cx, home.paths(), Arc::new(MemorySecrets::default()))
}

fn enable(hub: &Entity<Hub>, cx: &mut VisualTestContext, id: &str) {
    hub.update(cx, |hub, cx| hub.set_extension_active(id, true, cx));
    cx.run_until_parked();
}

fn disable(hub: &Entity<Hub>, cx: &mut VisualTestContext, id: &str) {
    hub.update(cx, |hub, cx| hub.set_extension_active(id, false, cx));
    cx.run_until_parked();
}

fn slot(hub: &Entity<Hub>, cx: &mut VisualTestContext, id: &str) -> Option<Rect> {
    hub.read_with(cx, |hub, _| hub.grid.rect(id))
}

fn card_ids(hub: &Entity<Hub>, cx: &mut VisualTestContext) -> Vec<String> {
    hub.read_with(cx, |hub, _| {
        hub.cards.iter().map(|c| c.id.clone()).collect()
    })
}

#[gpui::test]
fn first_run_has_no_active_extension(cx: &mut TestAppContext) {
    let home = Home::new();
    home.install_manifest_only("alpha");
    let (hub, cx) = open(cx, &home);

    assert!(card_ids(&hub, cx).is_empty(), "the canvas starts blank");
    hub.read_with(cx, |hub, _| {
        assert!(hub.registry.active.is_empty());
        let installed: Vec<_> = hub.registry.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(installed, ["alpha"], "installed but not started");
    });
    assert_eq!(home.read_config_file("extensions.toml"), None);
}

#[gpui::test]
fn migrates_existing_layout_to_active_list(cx: &mut TestAppContext) {
    let home = Home::new();
    for id in ["alpha", "beta"] {
        home.install_manifest_only(id);
    }
    home.write_config_file(
        "layout.toml",
        "[[card]]\nid = \"alpha\"\nx = 4\ny = 0\nw = 4\nh = 7\n\n\
         [[card]]\nid = \"beta\"\nx = 0\ny = 0\nw = 4\nh = 7\nhidden = true\n",
    );
    let (hub, cx) = open(cx, &home);

    assert_eq!(
        card_ids(&hub, cx),
        ["alpha"],
        "a hidden entry is not a card"
    );
    assert_eq!(slot(&hub, cx, "alpha"), Some(rect(4, 0)));
    let saved = home.read_config_file("extensions.toml").unwrap();
    assert!(
        saved.contains("alpha") && !saved.contains("beta"),
        "{saved}"
    );
}

#[gpui::test]
fn enable_adds_card_at_first_free_slot(cx: &mut TestAppContext) {
    let home = Home::new();
    for id in ["alpha", "beta"] {
        home.install_manifest_only(id);
    }
    let (hub, cx) = open(cx, &home);

    enable(&hub, cx, "alpha");
    assert_eq!(slot(&hub, cx, "alpha"), Some(rect(0, 0)));
    enable(&hub, cx, "beta");
    assert_eq!(slot(&hub, cx, "beta"), Some(rect(DEFAULT_W, 0)));

    let saved = load_layout(&home.paths().layout_file()).unwrap().layout;
    assert_eq!(saved.card.len(), 2);
    let active = home.read_config_file("extensions.toml").unwrap();
    assert!(
        active.contains("alpha") && active.contains("beta"),
        "{active}"
    );
}

#[gpui::test]
fn enable_without_space_goes_below_last_card(cx: &mut TestAppContext) {
    let home = Home::new();
    let ids = ["a", "b", "c", "d"];
    for id in ids {
        home.install_manifest_only(id);
    }
    let (hub, cx) = open(cx, &home);
    for id in ids {
        enable(&hub, cx, id);
    }

    // Three cards fill the width; the fourth does not fit in the 11 visible rows under them.
    assert_eq!(slot(&hub, cx, "c"), Some(rect(2 * DEFAULT_W, 0)));
    assert_eq!(slot(&hub, cx, "d"), Some(rect(0, DEFAULT_H)));
}

#[gpui::test]
fn disable_hides_card_and_keeps_slot(cx: &mut TestAppContext) {
    let home = Home::new();
    home.install_manifest_only("alpha");
    let (hub, cx) = open(cx, &home);
    enable(&hub, cx, "alpha");
    disable(&hub, cx, "alpha");

    assert!(card_ids(&hub, cx).is_empty());
    assert_eq!(slot(&hub, cx, "alpha"), None);
    let saved = load_layout(&home.paths().layout_file()).unwrap().layout;
    let entry = saved.card.iter().find(|p| p.id == "alpha").unwrap();
    assert!(entry.hidden);
    assert_eq!(entry.rect(), rect(0, 0));
    let active = home.read_config_file("extensions.toml").unwrap();
    assert!(!active.contains("alpha"), "{active}");
}

#[gpui::test]
fn reenable_falls_back_when_slot_taken(cx: &mut TestAppContext) {
    let home = Home::new();
    for id in ["alpha", "beta"] {
        home.install_manifest_only(id);
    }
    let (hub, cx) = open(cx, &home);
    enable(&hub, cx, "alpha");
    disable(&hub, cx, "alpha");
    enable(&hub, cx, "beta");
    assert_eq!(
        slot(&hub, cx, "beta"),
        Some(rect(0, 0)),
        "took the freed slot"
    );

    enable(&hub, cx, "alpha");
    assert_eq!(slot(&hub, cx, "alpha"), Some(rect(DEFAULT_W, 0)));

    // With its slot free again it goes back to it, even if an earlier spot is free too.
    disable(&hub, cx, "alpha");
    disable(&hub, cx, "beta");
    enable(&hub, cx, "alpha");
    assert_eq!(slot(&hub, cx, "alpha"), Some(rect(DEFAULT_W, 0)));
}

#[gpui::test]
fn missing_or_duplicate_id_is_listed_not_loaded(cx: &mut TestAppContext) {
    let home = Home::new();
    home.install_manifest_only("alpha");
    home.write_config_file(
        "extensions.toml",
        "active = [\"ghost\", \"alpha\", \"alpha\", \"../escape\"]\n",
    );
    let (hub, cx) = open(cx, &home);

    assert_eq!(card_ids(&hub, cx), ["alpha"], "started once");
    hub.read_with(cx, |hub, _| {
        assert_eq!(hub.registry.missing, ["ghost", "../escape"]);
        assert_eq!(hub.registry.duplicated, ["alpha"]);
    });
}

#[gpui::test]
fn corrupt_file_becomes_bak_and_empty(cx: &mut TestAppContext) {
    let home = Home::new();
    home.install_manifest_only("alpha");
    home.write_config_file("extensions.toml", "active = [");
    home.write_config_file("app.toml", "density = ");
    let (hub, cx) = open(cx, &home);

    let config = home.paths().config;
    for name in ["extensions.toml", "app.toml"] {
        assert!(!config.join(name).exists(), "{name} moved aside");
        assert!(
            config.join(format!("{name}.bak")).exists(),
            "{name}.bak kept"
        );
    }
    hub.read_with(cx, |hub, _| {
        assert!(hub.registry.active.is_empty());
        assert_eq!(hub.registry.prefs.density, Density::Comfortable);
        assert_eq!(
            hub.registry.warnings.len(),
            2,
            "{:?}",
            hub.registry.warnings
        );
    });
    assert!(card_ids(&hub, cx).is_empty());
}

#[gpui::test]
fn persists_across_restart(cx: &mut TestAppContext) {
    let home = Home::new();
    for id in ["alpha", "beta"] {
        home.install_manifest_only(id);
    }
    let beta = {
        let (first, window) = open(cx, &home);
        enable(&first, window, "alpha");
        enable(&first, window, "beta");
        disable(&first, window, "alpha");
        first.update(window, |hub, cx| hub.set_density(Density::Compact, cx));
        slot(&first, window, "beta")
    };

    let (second, window) = open(cx, &home);
    assert_eq!(card_ids(&second, window), ["beta"]);
    assert_eq!(slot(&second, window, "beta"), beta);
    second.read_with(window, |hub, _| {
        assert_eq!(hub.density, Density::Compact);
        assert!(hub.registry.hidden.iter().any(|p| p.id == "alpha"));
    });
}

#[gpui::test]
fn app_toml_keeps_unknown_keys(cx: &mut TestAppContext) {
    let home = Home::new();
    home.write_config_file(
        "app.toml",
        "density = \"confortavel\"\nnotifications = false\n\n[sidebar]\nnotes = true\n",
    );
    let (hub, cx) = open(cx, &home);
    assert!(!hub.read_with(cx, |hub, _| hub.notifications_enabled()));

    hub.update(cx, |hub, cx| hub.set_density(Density::Compact, cx));
    let saved = home.read_config_file("app.toml").unwrap();
    assert!(saved.contains("density = \"compacta\""), "{saved}");
    assert!(saved.contains("notifications = false"), "{saved}");
    assert!(
        saved.contains("[sidebar]") && saved.contains("notes = true"),
        "{saved}"
    );
}

#[gpui::test]
fn deactivating_the_expanded_card_clears_the_topbar(cx: &mut TestAppContext) {
    let home = Home::new();
    home.install_manifest_only("alpha");
    home.write_config_file("extensions.toml", "active = [\"alpha\"]\n");
    let (hub, cx) = open(cx, &home);
    hub.update(cx, |hub, cx| hub.expand_card("alpha", cx));
    cx.run_until_parked();
    let path = |hub: &Entity<Hub>, cx: &mut VisualTestContext| {
        hub.read_with(cx, |hub, cx| hub.topbar.read(cx).path().cloned())
    };
    assert!(path(&hub, cx).is_some());

    disable(&hub, cx, "alpha");
    assert_eq!(path(&hub, cx), None);
    assert_eq!(
        hub.read_with(cx, |hub, cx| hub.topbar.read(cx).panel_toggle()),
        None
    );
}

#[gpui::test]
fn switching_off_a_missing_or_repeated_row_removes_it(cx: &mut TestAppContext) {
    let home = Home::new();
    home.install_manifest_only("alpha");
    home.write_config_file(
        "extensions.toml",
        "active = [\"ghost\", \"alpha\", \"alpha\"]\n",
    );
    let (hub, cx) = open(cx, &home);
    let rows = |hub: &Entity<Hub>, cx: &mut VisualTestContext| {
        hub.read_with(cx, |hub, _| postil_app::settings::extension_rows(hub))
    };
    let ghost = |rows: &[postil_app::settings::ExtRow]| {
        rows.iter()
            .filter(|r| r.id == "ghost")
            .map(|r| r.active)
            .collect::<Vec<_>>()
    };
    assert_eq!(ghost(&rows(&hub, cx)), [true]);
    let repeated: Vec<bool> = rows(&hub, cx)
        .iter()
        .filter(|r| r.id == "alpha" && !r.installed)
        .map(|r| r.active)
        .collect();
    assert_eq!(repeated, [true], "the repeated row follows the real state");

    disable(&hub, cx, "ghost");
    disable(&hub, cx, "alpha");
    let after = rows(&hub, cx);
    assert!(ghost(&after).is_empty());
    assert!(after.iter().all(|r| r.installed), "no leftover rows");
    let saved = home.read_config_file("extensions.toml").unwrap();
    assert!(
        !saved.contains("ghost") && !saved.contains("alpha"),
        "{saved}"
    );
}

#[gpui::test]
fn the_notifications_preference_is_loaded_and_follows_the_switch(cx: &mut TestAppContext) {
    use std::sync::atomic::Ordering;

    let home = Home::new();
    home.write_config_file("app.toml", "notifications = false\n");
    let (hub, cx) = open(cx, &home);
    let flag = hub.read_with(cx, |hub, _| hub.registry.notifications.clone());
    assert!(
        !flag.load(Ordering::Relaxed),
        "read from app.toml at startup"
    );

    hub.update(cx, |hub, cx| hub.set_notifications(true, cx));
    assert!(flag.load(Ordering::Relaxed));
    hub.update(cx, |hub, cx| hub.set_notifications(false, cx));
    assert!(!flag.load(Ordering::Relaxed));
}
