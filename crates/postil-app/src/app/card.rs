//! Per-card state shown by the hub.

use std::rc::Rc;

use gpui::{FocusHandle, ScrollHandle};
use postil_host::{
    Button, Card, Command, Component, Event, FileReader, LoadError, Notice, SidePanel, SizeClass,
    Update, Worker,
};

use crate::render::{CommandSink, Outbox, Widgets};

/// The toast a card shows for a few seconds; `serial` tells a newer notice from an older one.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveNotice {
    pub text: String,
    pub action: Option<Button>,
    pub serial: u64,
}

/// Body then detail: a component's index in this sequence keys its editors and element ids, so
/// the two columns of an expanded card never share one.
pub fn all_components(card: &Card) -> impl Iterator<Item = &Component> {
    card.body.iter().chain(&card.detail)
}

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
    pub notice: Option<ActiveNotice>,
    notice_serial: u64,
    pub sidebar_scroll: ScrollHandle,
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
            notice: None,
            notice_serial: 0,
            sidebar_scroll: ScrollHandle::new(),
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
            notice: None,
            notice_serial: 0,
            sidebar_scroll: ScrollHandle::new(),
        }
    }

    /// Tells the extension whether the card fills the canvas.
    pub fn send_size(&self, class: SizeClass) {
        if let Some(sink) = &self.sink {
            sink.send(Command::Event(Event::Resized(class)));
        }
    }

    /// The side panel the extension last sent.
    pub fn side_panel(&self) -> Option<&SidePanel> {
        self.last_good.as_ref()?.side_panel.as_ref()
    }

    /// A failed call keeps the last good card and records the error next to it. Returns the
    /// serial of the notice the update brought, if any; it replaces the one on screen.
    pub fn record(&mut self, update: Update) -> Option<u64> {
        match update.result {
            Ok(mut card) => {
                self.error = None;
                let notice = card.notice.take();
                self.last_good = Some(card);
                notice.map(|notice| self.show_notice(notice))
            }
            Err(message) => {
                self.error = Some(message);
                None
            }
        }
    }

    fn show_notice(&mut self, notice: Notice) -> u64 {
        self.notice_serial += 1;
        self.notice = Some(ActiveNotice {
            text: notice.text,
            action: notice.action,
            serial: self.notice_serial,
        });
        self.notice_serial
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
