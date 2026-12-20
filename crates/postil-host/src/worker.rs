//! One thread per extension: serialises events, refreshes periodically, survives traps.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use async_channel::Sender as UpdateSender;

use crate::bindings::{Card, Event, SettingsSpec};
use crate::instance::Instance;
use crate::runtime::{CallError, Extension};

pub enum Command {
    Event(Event),
    /// Re-instantiates the component (the recovery path after a trap) and sends `init` again.
    Reload,
    /// Fetches the settings page; the answer goes to the sender, never to the card channel.
    Settings(UpdateSender<Result<SettingsSpec, String>>),
    /// `config.toml` changed: re-read it, refresh the HTTP policy and files root of the
    /// running instance without reloading it, and send `settings-changed`.
    ConfigChanged,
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
        let mut refresh = self
            .extension
            .manifest
            .refresh_secs
            .map(Duration::from_secs);
        self.reload(&mut refresh);
        loop {
            let next = match refresh {
                Some(period) => inbox.recv_timeout(period),
                None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(Command::Event(event)) => self.dispatch(event, &mut refresh),
                Ok(Command::Reload) => self.reload(&mut refresh),
                Ok(Command::Settings(answer)) => self.settings(&answer),
                Ok(Command::ConfigChanged) => self.config_changed(&mut refresh),
                Err(RecvTimeoutError::Timeout) => self.dispatch(Event::Refresh, &mut refresh),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn reload(&mut self, refresh: &mut Option<Duration>) {
        self.instance = None;
        if let Err(message) = self.extension.reload_config() {
            return self.publish(Err(message));
        }
        match self.extension.instantiate() {
            Ok(instance) => {
                self.instance = Some(instance);
                self.dispatch(self.extension.init_event(), refresh);
            }
            Err(message) => self.publish(Err(message)),
        }
    }

    fn settings(&mut self, answer: &UpdateSender<Result<SettingsSpec, String>>) {
        let result = match self.instance.as_mut() {
            Some(instance) => instance.settings(),
            None => Err(CallError::Failed("extension stopped; reload it".to_owned())),
        };
        if let Err(CallError::Trap(message)) = &result {
            self.instance = None;
            // The card must show the failure too, not only the settings page.
            self.publish(Err(message.clone()));
        }
        // The receiver is gone when the dialog closed before the answer arrived.
        let _ = answer.send_blocking(result.map_err(|e| e.message().to_owned()));
    }

    fn config_changed(&mut self, refresh: &mut Option<Duration>) {
        if let Err(message) = self.extension.reload_config() {
            return self.publish(Err(message));
        }
        if let Some(instance) = self.instance.as_mut() {
            instance.apply_config(self.extension.resolved());
        }
        let fields = self.extension.config.clone();
        self.dispatch(Event::SettingsChanged(fields), refresh);
    }

    /// Runs one event. A card's `refresh-secs` replaces the refresh period for the next wait.
    fn dispatch(&mut self, event: Event, refresh: &mut Option<Duration>) {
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
        if let Ok(card) = &result {
            if let Some(secs) = card.refresh_secs {
                *refresh = Some(Duration::from_secs(u64::from(secs.max(1))));
            } else {
                *refresh = self
                    .extension
                    .manifest
                    .refresh_secs
                    .map(Duration::from_secs);
            }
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
