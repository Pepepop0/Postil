//! Jira Cloud extension: filtered issue lists, issue detail, a weekly timesheet, worklog
//! writing and a timer. The only write is `POST .../issue/{key}/worklog`, sent from an
//! explicit click on a form button or a quick-log menu entry.
//!
//! The logic lives in `App` over the `Http` port, so it runs natively in tests; the wasm glue
//! below binds it to the host.

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

use postil_sdk::{Card, Event, Guest, SettingsSpec, export};

pub mod adf;
mod app;
mod app_connection;
mod app_detail;
mod app_form;
mod app_hours;
mod app_ids;
mod app_timer;
pub mod client;
mod detail_view;
pub mod duration;
pub mod endpoints;
mod expanded;
mod form;
mod form_view;
mod hours;
mod hours_view;
mod http;
pub mod jql;
pub mod key;
mod list_load;
mod list_view;
mod model;
pub mod settings;
mod settings_spec;
mod state;
mod storage;
pub mod time;
pub mod timer;
mod view_common;
mod worklog;

pub use app::App;
pub use http::{HostHttp, Http, Response};
pub use storage::{HostStorage, Storage};

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

struct Jira;

fn with_app<T>(run: impl FnOnce(&mut App) -> T) -> T {
    APP.with(|slot| {
        let mut slot = slot.borrow_mut();
        let app = slot.get_or_insert_with(|| {
            App::new(
                Box::new(HostHttp),
                Box::new(HostStorage),
                Box::new(unix_now),
            )
        });
        run(app)
    })
}

impl Guest for Jira {
    fn settings() -> SettingsSpec {
        with_app(|app| app.settings_spec())
    }

    fn update(event: Event) -> Result<Card, String> {
        with_app(|app| app.update(event))
    }
}

export!(Jira);
