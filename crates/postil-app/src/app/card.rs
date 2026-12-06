//! Per-card state shown by the hub.

use std::rc::Rc;

use postil_host::{Card, LoadError, Update, Worker};

use crate::render::{CommandSink, Widgets};

pub struct CardState {
    pub id: String,
    pub title: String,
    /// `None` when the extension failed to load: there is nothing to reload.
    pub sink: Option<Rc<dyn CommandSink>>,
    pub last_good: Option<Card>,
    pub error: Option<String>,
    pub widgets: Widgets,
}

impl CardState {
    pub fn running(worker: Worker) -> Self {
        let (id, title) = (worker.id.clone(), worker.title.clone());
        Self::with_sink(&id, &title, Rc::new(worker))
    }

    pub fn with_sink(id: &str, title: &str, sink: Rc<dyn CommandSink>) -> Self {
        Self {
            id: id.to_string(),
            title: title.to_string(),
            sink: Some(sink),
            last_good: None,
            error: None,
            widgets: Widgets::default(),
        }
    }

    pub fn load_failed(error: LoadError) -> Self {
        Self {
            title: error.id.clone(),
            id: error.id,
            sink: None,
            last_good: None,
            error: Some(error.message),
            widgets: Widgets::default(),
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
