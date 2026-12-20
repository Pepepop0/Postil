//! Shared setup: homes with extension folders and a hub over them.

use std::sync::Arc;

use gpui::{Entity, TestAppContext, VisualTestContext};
use postil_app::app::Hub;

use crate::fakes::{Home, MemorySecrets, open_hub};

/// A home where every id is installed; the `active` ones start as (error) cards.
pub fn home_with(installed: &[&str], active: &[&str]) -> Home {
    let home = Home::new();
    for id in installed {
        home.install_manifest_only(id);
    }
    if !active.is_empty() {
        let list: Vec<String> = active.iter().map(|id| format!("\"{id}\"")).collect();
        let text = format!("active = [{}]\n", list.join(", "));
        home.write_config_file("extensions.toml", &text);
    }
    home
}

/// The hub over `home` with the key bindings of the widgets and the palette loaded and the
/// window active, as the app has them.
pub fn open<'a>(
    cx: &'a mut TestAppContext,
    home: &Home,
) -> (Entity<Hub>, &'a mut VisualTestContext) {
    cx.update(|cx| {
        postil_app::widgets::bind_keys(cx);
        postil_app::palette::bind_keys(cx);
    });
    let (hub, cx) = open_hub(cx, home.paths(), Arc::new(MemorySecrets::default()));
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (hub, cx)
}

/// Types `text` one key at a time.
pub fn type_text(cx: &mut VisualTestContext, text: &str) {
    let keys: Vec<String> = text
        .chars()
        .map(|c| match c {
            ' ' => "space".to_owned(),
            other => other.to_string(),
        })
        .collect();
    cx.simulate_keystrokes(&keys.join(" "));
}
