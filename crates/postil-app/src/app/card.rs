//! Per-card state shown by the hub.

use std::rc::Rc;

use gpui::FocusHandle;
use postil_host::{Card, FileReader, LoadError, Update, Worker};

use crate::render::{CommandSink, Outbox, Widgets};

pub struct CardState {
    pub id: String,
    pub title: String,
    /// `None` when the extension failed to load: there is nothing to reload.
    pub sink: Option<Rc<dyn CommandSink>>,
    pub last_good: Option<Card>,
    pub error: Option<String>,
    pub widgets: Widgets,
    /// Read-only access to the extension's files root, for images.
    pub files: Option<FileReader>,
    /// Created by the hub; the card gets keyboard shortcuts while it holds focus.
    pub focus: Option<FocusHandle>,
}

impl CardState {
    pub fn running(worker: Worker, files: Option<FileReader>) -> Self {
        let (id, title) = (worker.id.clone(), worker.title.clone());
        Self {
            files,
            ..Self::with_sink(&id, &title, Rc::new(worker))
        }
    }

    pub fn with_sink(id: &str, title: &str, sink: Rc<dyn CommandSink>) -> Self {
        Self {
            id: id.to_string(),
            title: title.to_string(),
            sink: Some(sink),
            last_good: None,
            error: None,
            widgets: Widgets::default(),
            files: None,
            focus: None,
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
            files: None,
            focus: None,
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

    /// Sends to the extension, flushing unreported document edits first.
    pub fn outbox(&self) -> Outbox {
        Outbox {
            sink: self.sink.clone(),
            documents: self.widgets.documents.values().cloned().collect(),
        }
    }

    pub fn display_title(&self) -> &str {
        self.last_good.as_ref().map_or(&self.title, |c| &c.title)
    }
}
