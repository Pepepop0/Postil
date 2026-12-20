//! Tasks extension: a to-do list with priorities, deadlines, repeats, events, reminders and
//! Portuguese natural-language capture, kept in `tasks.json` in the extension's storage.
//!
//! The logic lives in `App` over the `Ports` traits, so it runs natively in tests; the wasm
//! glue below binds it to the host.

use std::cell::RefCell;
use std::time::{SystemTime, UNIX_EPOCH};

use postil_sdk::{Card, Event, Guest, SettingsSpec, export};

mod app;
mod card;
pub mod date;
mod ids;
pub mod labels;
pub mod palette;
mod ports;
pub mod quickadd;
pub mod reminders;
pub mod repeat;
pub mod settings;
mod store;
pub mod task;
pub mod views;

pub use app::App;
pub use ports::{HostNotifier, HostStorage, Notifier, Ports, Storage};

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

fn host_ports() -> Ports {
    Ports {
        storage: Box::new(HostStorage),
        notifier: Box::new(HostNotifier),
        clock: Box::new(unix_now),
    }
}

struct Tasks;

impl Guest for Tasks {
    fn settings() -> SettingsSpec {
        settings::spec()
    }

    fn update(event: Event) -> Result<Card, String> {
        APP.with(|slot| {
            let mut slot = slot.borrow_mut();
            let app = slot.get_or_insert_with(|| App::new(host_ports()));
            app.update(event)
        })
    }
}

export!(Tasks);
