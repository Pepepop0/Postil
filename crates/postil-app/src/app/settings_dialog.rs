//! Opening the Settings dialog.

use gpui::{AppContext, Context, Entity, Window};

use super::hub::Hub;
use crate::settings::{GeneralInit, Page, SettingsEvent, SettingsView};
use crate::widgets::{Dialog, DialogClosed};

const DIALOG_SIZE: (f32, f32) = (1000.0, 720.0);

/// The dialog and the content it shows.
pub struct OpenSettingsDialog {
    pub(super) dialog: Entity<Dialog>,
    pub(super) view: Entity<SettingsView>,
}

impl Hub {
    /// Opens Settings over the canvas; does nothing while it is already open.
    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_on(Page::General, window, cx);
    }

    /// Like [`Hub::open_settings`], showing `page` first.
    pub fn open_settings_on(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings.is_some() || self.palette.is_some() {
            return;
        }
        let ids: Vec<String> = self.registry.active.clone();
        for id in &ids {
            self.request_settings(id, cx);
        }
        let init = GeneralInit {
            density: self.density,
            organize: self.organize_mode(),
            notifications: self.notifications_enabled(),
        };
        let hub = cx.entity();
        let view = cx.new(|cx| SettingsView::new(hub, init, window, cx));
        if page != Page::General {
            view.update(cx, |view, cx| view.show_page(page, window, cx));
        }
        let dialog = cx.new(|cx| Dialog::new(view.clone(), DIALOG_SIZE, window, cx));
        cx.subscribe(&dialog, |hub, _, _: &DialogClosed, cx| {
            hub.settings = None;
            cx.notify();
        })
        .detach();
        let closing = dialog.downgrade();
        cx.subscribe_in(&view, window, move |_, _, _: &SettingsEvent, window, cx| {
            // An Err means the dialog is already gone.
            let _ = closing.update(cx, |dialog, cx| dialog.close(window, cx));
        })
        .detach();
        self.settings = Some(OpenSettingsDialog { dialog, view });
        cx.notify();
    }

    /// The content of the open Settings dialog.
    pub fn settings_view(&self) -> Option<Entity<SettingsView>> {
        self.settings.as_ref().map(|open| open.view.clone())
    }

    pub fn settings_open(&self) -> bool {
        self.settings.is_some()
    }
}
