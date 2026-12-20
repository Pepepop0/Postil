//! Writing the state files the hub owns: the active extensions and the preferences.

use std::sync::atomic::Ordering;

use gpui::Context;

use super::hub::Hub;
use crate::state::{self, ActiveExtensions};

impl Hub {
    pub(super) fn persist_active(&mut self) {
        let Some(paths) = self.registry.paths() else {
            return;
        };
        let file = paths.extensions_file();
        let value = ActiveExtensions {
            active: self.registry.active.clone(),
        };
        if let Err(message) = state::save_active(&file, &value) {
            self.report(message);
        }
    }

    pub(super) fn persist_prefs(&mut self) {
        let Some(paths) = self.registry.paths() else {
            return;
        };
        let file = paths.app_file();
        if let Err(message) = state::save_prefs(&file, &self.registry.prefs) {
            self.report(message);
        }
    }

    pub fn notifications_enabled(&self) -> bool {
        self.registry.prefs.notifications
    }

    pub fn set_notifications(&mut self, on: bool, cx: &mut Context<Self>) {
        self.registry.prefs.notifications = on;
        self.registry.notifications.store(on, Ordering::Relaxed);
        self.persist_prefs();
        cx.notify();
    }
}
