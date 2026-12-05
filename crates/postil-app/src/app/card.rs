//! Per-card state shown by the hub.

use std::rc::Rc;

use postil_host::{Card, LoadError, Update, Worker};

use crate::render::Widgets;

pub struct CardState {
    pub id: String,
    pub title: String,
    /// `None` when the extension failed to load: there is nothing to reload.
    pub worker: Option<Rc<Worker>>,
    pub last_good: Option<Card>,
    pub error: Option<String>,
    pub widgets: Widgets,
}

impl CardState {
    pub fn running(worker: Worker) -> Self {
        Self {
            id: worker.id.clone(),
            title: worker.title.clone(),
            worker: Some(Rc::new(worker)),
            last_good: None,
            error: None,
            widgets: Widgets::new(),
        }
    }

    pub fn load_failed(error: LoadError) -> Self {
        Self {
            title: error.id.clone(),
            id: error.id,
            worker: None,
            last_good: None,
            error: Some(error.message),
            widgets: Widgets::new(),
        }
    }

    /// A failed call keeps the last good card and records the error next to it.
    pub fn record(&mut self, update: Update) {
        match update.result {
            Ok(card) => {
                self.last_good = Some(card);
                self.error = None;
            }
            Err(message) => self.error = Some(message),
        }
    }

    pub fn display_title(&self) -> &str {
        self.last_good.as_ref().map_or(&self.title, |c| &c.title)
    }
}
