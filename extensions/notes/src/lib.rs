//! Notes extension: one markdown file per note under the user's notes folder, with folders,
//! colors, pins, search, an archive and manual ordering kept in `.postil-notes.json`.
//!
//! The logic lives in `App` over the `Files` port, so it runs natively in tests; the wasm glue
//! below binds it to the host.

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

use postil_sdk::{Card, Event, Guest, SettingsSpec, export};

mod app;
mod cleanup;
mod clock;
mod detail_events;
mod files;
mod folders;
mod ids;
mod list_events;
mod listing;
mod meta;
mod names;
mod ops;
mod organize;
mod record;
mod scan;
mod settings;
mod settings_spec;
mod split;
mod store;
mod text;
mod view_archive;
mod view_common;
mod view_detail;
mod view_item;
mod view_list;
mod view_panel;
mod view_split;

pub use app::App;
pub use files::{Entry, Files, HostFiles};

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

struct Notes;

fn with_app<T>(run: impl FnOnce(&mut App) -> T) -> T {
    APP.with(|slot| {
        let mut slot = slot.borrow_mut();
        let app = slot.get_or_insert_with(|| App::new(Box::new(HostFiles), Box::new(unix_now)));
        run(app)
    })
}

impl Guest for Notes {
    fn settings() -> SettingsSpec {
        with_app(|app| app.settings_spec())
    }

    fn update(event: Event) -> Result<Card, String> {
        with_app(|app| app.update(event))
    }
}

export!(Notes);
