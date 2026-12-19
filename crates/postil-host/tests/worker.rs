//! The worker thread: periodic refresh follows the card's `refresh-secs`.

mod common;

use std::time::{Duration, Instant};

use common::{FakeSecrets, card_text, fakes, host};
use postil_host::testing::install_extension;
use postil_host::{Command, Event, Update};

fn next_text(updates: &async_channel::Receiver<Update>, within: Duration) -> Option<String> {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if let Ok(update) = updates.try_recv() {
            return Some(card_text(&update.result.expect("card")));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn start() -> (
    postil_host::Worker,
    async_channel::Receiver<Update>,
    tempfile::TempDir,
) {
    let fakes = fakes(FakeSecrets::default());
    let dir = tempfile::tempdir().unwrap();
    let ext_dir = install_extension(&dir.path().join("extensions"), "fixture", "");
    let host = host(
        fakes.ports.clone(),
        &dir.path().join("data"),
        Duration::from_secs(5),
    );
    let extension = host.load(&ext_dir).unwrap();
    let (sender, updates) = async_channel::unbounded();
    let worker = extension.start(sender);
    assert_eq!(
        next_text(&updates, Duration::from_secs(5)).as_deref(),
        Some("hello")
    );
    (worker, updates, dir)
}

#[test]
fn card_refresh_secs_overrides_manifest() {
    let (worker, updates, _dir) = start();
    // The fixture manifest has no `refresh_secs`; only the card asks for a refresh.
    worker.send(Command::Event(Event::Action("fast-refresh".into())));
    assert_eq!(
        next_text(&updates, Duration::from_secs(2)).as_deref(),
        Some("fast")
    );
    assert_eq!(
        next_text(&updates, Duration::from_secs(3)).as_deref(),
        Some("refreshed")
    );
}

#[test]
fn card_without_refresh_secs_returns_to_manifest() {
    let (worker, updates, _dir) = start();
    worker.send(Command::Event(Event::Action("fast-refresh".into())));
    assert_eq!(
        next_text(&updates, Duration::from_secs(2)).as_deref(),
        Some("fast")
    );
    assert_eq!(
        next_text(&updates, Duration::from_secs(3)).as_deref(),
        Some("refreshed")
    );
    // The refreshed card has no `refresh-secs`, so the manifest (none) applies again.
    assert_eq!(next_text(&updates, Duration::from_millis(2500)), None);
}
