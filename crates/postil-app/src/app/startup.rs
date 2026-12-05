//! Loads paths, the host and the extensions; starts one worker per loaded extension.

use async_channel::Sender;
use postil_host::{Host, Limits, Ports, Update};

use super::card::CardState;
use crate::grid::{Grid, load_layout};
use crate::paths::Paths;

pub struct Startup {
    pub paths: Option<Paths>,
    pub cards: Vec<CardState>,
    pub grid: Grid,
    /// Problems to show to the user; the app keeps running with whatever did load.
    pub notices: Vec<String>,
}

/// Loads everything under `paths`. A failure is reported in `notices`, never fatal.
pub fn start(paths: Paths, updates: Sender<Update>) -> Startup {
    let mut startup = Startup {
        paths: None,
        cards: Vec::new(),
        grid: Grid::default(),
        notices: Vec::new(),
    };
    if let Err(message) = load(&mut startup, paths, updates) {
        eprintln!("postil: {message}");
        startup.notices.push(message);
    }
    startup
}

fn load(startup: &mut Startup, paths: Paths, updates: Sender<Update>) -> Result<(), String> {
    let host = Host::new(Ports::production(), paths.data.clone(), Limits::default())?;
    for result in host.scan(&paths.extensions)? {
        startup.cards.push(match result {
            Ok(extension) => CardState::running(extension.start(updates.clone())),
            Err(error) => CardState::load_failed(error),
        });
    }
    let ids: Vec<String> = startup.cards.iter().map(|c| c.id.clone()).collect();
    let layout = load_layout(&paths.layout_file()).unwrap_or_else(|message| {
        eprintln!("postil: {message}");
        startup.notices.push(message);
        Default::default()
    });
    startup.grid = Grid::from_layout(&layout, &ids);
    startup.paths = Some(paths);
    Ok(())
}
