use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{App, Entity, EventEmitter, TestAppContext, VisualTestContext};
use postil_app::app::Hub;
use postil_app::settings::{
    Control, ExtensionPage, Page, SettingRow, SettingsView, bind_keys as bind_settings_keys,
};
use postil_app::widgets::TextField;
use postil_host::testing::install_extension_as;

use crate::fakes::{Home, MemorySecrets, open_hub};

pub const FIXTURE: &str = "fixture";

pub struct Env {
    pub home: Home,
    pub secrets: Arc<MemorySecrets>,
    pub hub: Entity<Hub>,
    pub view: Entity<SettingsView>,
}

/// Runs the app until `done` holds; extension threads answer in real time.
pub fn settle(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    for _ in 0..500 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting for the extension");
}

/// A home with the fixture extension installed and active, Settings open on Geral.
pub fn open_settings(
    cx: &mut TestAppContext,
    secrets: Arc<MemorySecrets>,
) -> (Env, &mut VisualTestContext) {
    let home = Home::new();
    install_extension_as(&home.paths().extensions, FIXTURE, FIXTURE, "");
    home.write_config_file("extensions.toml", "active = [\"fixture\"]\n");
    cx.update(bind_settings_keys);
    let (hub, cx) = open_hub(cx, home.paths(), secrets.clone());
    cx.executor().allow_parking();
    settle(cx, |cx| {
        hub.read_with(cx, |hub, _| hub.cards.iter().all(|c| c.last_good.is_some()))
    });
    hub.update_in(cx, |hub, window, cx| hub.open_settings(window, cx));
    cx.run_until_parked();
    let view = hub.read_with(cx, |hub, _| hub.settings_view()).unwrap();
    (
        Env {
            home,
            secrets,
            hub,
            view,
        },
        cx,
    )
}

/// Opens the fixture's page and waits for its rows.
pub fn show_fixture_page(env: &Env, cx: &mut VisualTestContext) -> Entity<ExtensionPage> {
    env.view.update_in(cx, |view, window, cx| {
        view.show_page(Page::Extension(FIXTURE.to_owned()), window, cx)
    });
    let page = env
        .view
        .read_with(cx, |view, _| view.extension_page().cloned())
        .unwrap();
    settle(cx, |cx| {
        page.read_with(cx, |page, cx| page.row("ping", cx).is_some())
    });
    page
}

pub fn row(
    page: &Entity<ExtensionPage>,
    cx: &mut VisualTestContext,
    key: &str,
) -> Entity<SettingRow> {
    page.read_with(cx, |page, cx| page.row(key, cx))
        .unwrap_or_else(|| panic!("no row {key}"))
}

pub fn text_field(row: &Entity<SettingRow>, cx: &mut VisualTestContext) -> Entity<TextField> {
    row.read_with(cx, |row, _| match row.control() {
        Control::Text(field) => field.clone(),
        Control::Secret(secret) => secret.field.clone(),
        _ => panic!("not a text control"),
    })
}

pub fn config_text(env: &Env) -> String {
    let file = env
        .home
        .paths()
        .extensions
        .join(FIXTURE)
        .join("config.toml");
    std::fs::read_to_string(file).unwrap_or_default()
}

/// Every event `entity` emits from now on.
pub fn collect<T, E>(cx: &mut VisualTestContext, entity: &Entity<T>) -> Rc<RefCell<Vec<E>>>
where
    T: EventEmitter<E> + 'static,
    E: Clone + 'static,
{
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    cx.update(|_, cx: &mut App| {
        cx.subscribe(entity, move |_, event: &E, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach();
    });
    events
}
