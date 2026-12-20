//! Loads paths, the host and the state files; starts one worker per active extension.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use async_channel::Receiver;
use postil_host::{Host, Limits, Ports, Update};

use super::card::CardState;
use super::notifier::PreferenceNotifier;
use super::registry::{Registry, discover};
use crate::grid::{Grid, Layout, Placement, load_layout};
use crate::paths::Paths;
use crate::state::{self, Loaded};

pub struct Startup {
    pub paths: Option<Paths>,
    pub cards: Vec<CardState>,
    pub grid: Grid,
    pub registry: Registry,
    /// Problems to show to the user; the app keeps running with whatever did load.
    pub notices: Vec<String>,
    pub updates: Receiver<Update>,
}

impl Startup {
    /// Nothing loaded; the notice explains why.
    pub fn failed(message: String) -> Self {
        let mut startup = Self::empty();
        startup.notices.push(message);
        startup
    }

    fn empty() -> Self {
        let (sender, updates) = async_channel::unbounded();
        Self {
            paths: None,
            cards: Vec::new(),
            grid: Grid::default(),
            registry: Registry::new(sender),
            notices: Vec::new(),
            updates,
        }
    }
}

pub fn start(paths: Paths, mut ports: Ports) -> Startup {
    let mut startup = Startup::empty();
    let flag = startup.registry.notifications.clone();
    ports.notifier = Arc::new(PreferenceNotifier::new(ports.notifier, flag));
    if let Err(message) = load(&mut startup, paths, ports) {
        startup.notices.push(message);
    }
    startup
}

fn load(startup: &mut Startup, paths: Paths, ports: Ports) -> Result<(), String> {
    let host = Host::new(ports, paths.data.clone(), Limits::default())?;
    let layout = saved_layout(startup, &paths);
    startup.registry.attach(host, paths.clone());
    startup.registry.entries = discover(&paths.extensions)?;
    load_state(startup, &paths, &layout);
    start_active(startup);
    let ids: Vec<String> = startup.cards.iter().map(|c| c.id.clone()).collect();
    startup.grid = Grid::from_layout(&layout, &ids);
    startup.registry.hidden = remembered_slots(&layout, &ids);
    startup.paths = Some(paths);
    Ok(())
}

/// The active list and the preferences; an unreadable file starts empty and warns in Settings.
fn load_state(startup: &mut Startup, paths: &Paths, layout: &Layout) {
    let registry = &mut startup.registry;
    let active = settled(
        state::load_active(&paths.extensions_file(), layout),
        &mut startup.notices,
        &mut registry.warnings,
    );
    let installed: Vec<String> = registry.entries.iter().map(|e| e.id.clone()).collect();
    let plan = state::plan(&active.active, &installed);
    registry.active = plan.start;
    registry.active.extend(plan.absent.iter().cloned());
    registry.missing = plan.absent;
    registry.duplicated = plan.duplicated;
    registry.prefs = settled(
        state::load_prefs(&paths.app_file()),
        &mut startup.notices,
        &mut registry.warnings,
    );
    let enabled = registry.prefs.notifications;
    registry.notifications.store(enabled, Ordering::Relaxed);
}

/// The value of a state file; a warning goes to Settings, an unreadable file to the canvas.
fn settled<T: Default>(
    loaded: Result<Loaded<T>, String>,
    notices: &mut Vec<String>,
    warnings: &mut Vec<String>,
) -> T {
    match loaded {
        Ok(loaded) => {
            warnings.extend(loaded.warning);
            loaded.value
        }
        Err(message) => {
            notices.push(message);
            T::default()
        }
    }
}

fn start_active(startup: &mut Startup) {
    let to_start: Vec<String> = (startup.registry.active.iter())
        .filter(|id| startup.registry.entry(id).is_some())
        .cloned()
        .collect();
    for id in to_start {
        let Some(loader) = startup.registry.loader(&id) else {
            continue;
        };
        let card = startup.registry.run_card(&id, loader.load());
        startup.cards.push(card);
    }
}

/// The slots in the layout of everything that has no card: kept for when it is activated.
fn remembered_slots(layout: &Layout, shown: &[String]) -> Vec<Placement> {
    let mut slots: Vec<Placement> = Vec::new();
    for placement in &layout.card {
        let kept = slots.iter().any(|slot| slot.id == placement.id);
        if shown.contains(&placement.id) || kept {
            continue;
        }
        slots.push(Placement::hidden(&placement.id, placement.rect()));
    }
    slots
}

fn saved_layout(startup: &mut Startup, paths: &Paths) -> Layout {
    match load_layout(&paths.layout_file()) {
        Ok(loaded) => {
            startup.notices.extend(loaded.notice);
            loaded.layout
        }
        Err(message) => {
            startup.notices.push(message);
            Layout::default()
        }
    }
}
