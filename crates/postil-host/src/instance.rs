//! A running instance of an extension component.

use wasmtime::Store;

use crate::bindings::{self, Card, Event, SettingsSpec};
use crate::config::Resolved;
use crate::runtime::CallError;
use crate::state::HostState;

pub struct Instance {
    store: Store<HostState>,
    bindings: bindings::Extension,
}

impl Instance {
    pub(crate) fn new(store: Store<HostState>, bindings: bindings::Extension) -> Self {
        Self { store, bindings }
    }

    pub fn update(&mut self, event: Event) -> Result<Card, CallError> {
        self.start_call();
        match self.bindings.call_update(&mut self.store, &event) {
            Ok(Ok(card)) => Ok(card),
            Ok(Err(message)) => Err(CallError::Failed(message)),
            Err(trap) => Err(trap_error(&trap)),
        }
    }

    /// The settings page the extension declares right now.
    pub fn settings(&mut self) -> Result<SettingsSpec, CallError> {
        self.start_call();
        self.bindings
            .call_settings(&mut self.store)
            .map_err(|trap| trap_error(&trap))
    }

    /// Swaps the config-derived policies of the running instance without re-instantiating.
    pub(crate) fn apply_config(&mut self, resolved: Resolved) {
        let state = self.store.data_mut();
        state.policy = resolved.policy;
        state.files = resolved.files;
    }

    fn start_call(&mut self) {
        self.store.data_mut().clock.restart();
        self.store.set_epoch_deadline(1);
    }
}

fn trap_error(trap: &wasmtime::Error) -> CallError {
    CallError::Trap(format!("extension trapped: {trap:#}"))
}
