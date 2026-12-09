//! Loads paths, the host and the extensions; starts one worker per loaded extension.

use async_channel::Receiver;
use postil_host::{Host, Limits, Ports, Update};

use super::card::CardState;
use crate::grid::{Grid, Layout, load_layout};
use crate::paths::Paths;

pub struct Startup {
    pub paths: Option<Paths>,
    pub cards: Vec<CardState>,
    pub grid: Grid,
    /// Problems to show to the user; the app keeps running with whatever did load.
    pub notices: Vec<String>,
    pub updates: Receiver<Update>,
}

impl Startup {
    /// Nothing loaded; the notice explains why.
    pub fn failed(message: String) -> Self {
        let (_, updates) = async_channel::unbounded();
        Self {
            paths: None,
            cards: Vec::new(),
            grid: Grid::default(),
            notices: vec![message],
            updates,
        }
    }
}

pub fn start(paths: Paths) -> Startup {
    let (sender, updates) = async_channel::unbounded();
    let mut startup = Startup {
        paths: None,
        cards: Vec::new(),
        grid: Grid::default(),
        notices: Vec::new(),
        updates,
    };
    if let Err(message) = load(&mut startup, paths, sender) {
        startup.notices.push(message);
    }
    startup
}

fn load(
    startup: &mut Startup,
    paths: Paths,
    updates: async_channel::Sender<Update>,
) -> Result<(), String> {
    let host = Host::new(Ports::production(), paths.data.clone(), Limits::default())?;
    for result in host.scan(&paths.extensions)? {
        startup.cards.push(match result {
            Ok(extension) => {
                let files = extension.file_reader();
                CardState::running(extension.start(updates.clone()), files)
            }
            Err(error) => CardState::load_failed(error),
        });
    }
    let ids: Vec<String> = startup.cards.iter().map(|c| c.id.clone()).collect();
    let layout = saved_layout(startup, &paths);
    startup.grid = Grid::from_layout(&layout, &ids);
    startup.paths = Some(paths);
    Ok(())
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
