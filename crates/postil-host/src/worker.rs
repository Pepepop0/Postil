//! One thread per extension: serialises events, refreshes periodically, survives traps.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use async_channel::Sender as UpdateSender;

use crate::bindings::{Card, Event};
use crate::runtime::{CallError, Extension, Instance};

pub enum Command {
    Event(Event),
    /// Re-instantiates the component (the recovery path after a trap) and sends `init` again.
    Reload,
}

/// Result of a call, delivered to whoever renders the card.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub extension: String,
    pub result: Result<Card, String>,
}

/// Handle to a running extension thread. Dropping it stops the thread after its current call.
pub struct Worker {
    pub id: String,
    pub title: String,
    commands: Sender<Command>,
}

impl Worker {
    pub fn send(&self, command: Command) {
        // A dead worker means the app is shutting down; nothing useful to report.
        let _ = self.commands.send(command);
    }
}

impl Extension {
    pub fn start(self, updates: UpdateSender<Update>) -> Worker {
        let (commands, inbox) = mpsc::channel();
        let worker = Worker {
            id: self.manifest.id.clone(),
            title: self.manifest.title.clone(),
            commands,
        };
        let name = format!("ext-{}", worker.id);
        thread::Builder::new()
            .name(name)
            .spawn(move || {
                Runner {
                    extension: self,
                    updates,
                    instance: None,
                }
                .run(inbox)
            })
            .expect("failed to spawn extension thread");
        worker
    }
}

struct Runner {
    extension: Extension,
    updates: UpdateSender<Update>,
    instance: Option<Instance>,
}

impl Runner {
    fn run(mut self, inbox: mpsc::Receiver<Command>) {
        self.reload();
        let refresh = self
            .extension
            .manifest
            .refresh_secs
            .map(Duration::from_secs);
        loop {
            let next = match refresh {
                Some(period) => inbox.recv_timeout(period),
                None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(Command::Event(event)) => self.dispatch(event),
                Ok(Command::Reload) => self.reload(),
                Err(RecvTimeoutError::Timeout) => self.dispatch(Event::Refresh),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn reload(&mut self) {
        self.instance = None;
        match self.extension.instantiate() {
            Ok(instance) => {
                self.instance = Some(instance);
                self.dispatch(self.extension.init_event());
            }
            Err(message) => self.publish(Err(message)),
        }
    }

    fn dispatch(&mut self, event: Event) {
        let Some(instance) = self.instance.as_mut() else {
            // Keep the trap message visible: periodic refreshes must not overwrite it.
            if event == Event::Refresh {
                return;
            }
            return self.publish(Err("extension stopped; reload it".to_owned()));
        };
        let result = instance.update(event);
        if matches!(result, Err(CallError::Trap(_))) {
            self.instance = None;
        }
        self.publish(result.map_err(|e| e.message().to_owned()));
    }

    fn publish(&self, result: Result<Card, String>) {
        let update = Update {
            extension: self.extension.manifest.id.clone(),
            result,
        };
        // The receiver is gone only when the app closed.
        let _ = self.updates.send_blocking(update);
    }
}
