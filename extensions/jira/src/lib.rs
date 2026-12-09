//! Jira Cloud extension: filtered issue lists, issue detail and a weekly timesheet.
//! Strictly read-only: the only network primitive is `Http::get`.
//!
//! The logic lives in `App` over the `Http` port, so it runs natively in tests; the wasm glue
//! below binds it to the host.

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

use postil_sdk::{Card, Event, Guest, export};

pub mod adf;
mod app;
mod app_detail;
mod app_hours;
mod app_ids;
pub mod client;
mod detail_view;
pub mod endpoints;
mod hours;
mod hours_view;
mod http;
pub mod jql;
pub mod key;
mod list_load;
mod list_view;
mod model;
pub mod settings;
mod state;
pub mod time;
mod view_common;

pub use app::App;
pub use http::{HostHttp, Http, Response};

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

struct Jira;

impl Guest for Jira {
    fn update(event: Event) -> Result<Card, String> {
        APP.with(|slot| {
            let mut slot = slot.borrow_mut();
            let app = slot.get_or_insert_with(|| App::new(Box::new(HostHttp), Box::new(unix_now)));
            app.update(event)
        })
    }
}

export!(Jira);
