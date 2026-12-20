//! What Settings needs from the running extensions: their settings page, committing a value
//! and pressing an action.

use gpui::Context;
use postil_host::{Command, Event, LoadResult, SettingsSpec};

use super::hub::Hub;

impl Hub {
    /// Asks the extension for its settings page; the answer lands in its registry entry.
    pub fn request_settings(&mut self, id: &str, cx: &mut Context<Self>) {
        let sink = self.cards.iter().find(|c| c.id == id);
        let Some(sink) = sink.and_then(|card| card.sink.clone()) else {
            return;
        };
        let (answer, reply) = async_channel::bounded(1);
        sink.send(Command::Settings(answer));
        let id = id.to_owned();
        cx.spawn(async move |this, cx| {
            let Ok(result) = reply.recv().await else {
                return;
            };
            // An Err means the hub is gone.
            let _ = this.update(cx, |hub, cx| hub.store_spec(&id, result, cx));
        })
        .detach();
    }

    fn store_spec(
        &mut self,
        id: &str,
        result: Result<SettingsSpec, String>,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.registry.entry_mut(id) else {
            return;
        };
        entry.spec = Some(result);
        cx.notify();
    }

    /// Stores one setting through the extension's host side and tells the running extension.
    /// The error is for the row to show; nothing is written then.
    pub fn commit_setting(
        &mut self,
        id: &str,
        key: &str,
        value: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let entry = self.registry.entry(id).ok_or("unknown extension")?;
        let extension = entry
            .extension
            .as_ref()
            .ok_or("the extension is not running")?;
        let Some(Ok(spec)) = &entry.spec else {
            return Err("the settings page is not loaded".to_owned());
        };
        extension.commit_setting(spec, key, value)?;
        if let Some(sink) = self
            .cards
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.sink.clone())
        {
            sink.send(Command::ConfigChanged);
        }
        self.reload_copy(id, cx);
        self.request_settings(id, cx);
        Ok(())
    }

    /// Reloads the app's own copy of the extension so its config and files root are current.
    fn reload_copy(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(loader) = self.registry.loader(id) else {
            return;
        };
        let id = id.to_owned();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { loader.load() })
                .await;
            // An Err means the hub is gone.
            let _ = this.update(cx, |hub, cx| hub.store_copy(&id, result, cx));
        })
        .detach();
    }

    fn store_copy(&mut self, id: &str, result: LoadResult, cx: &mut Context<Self>) {
        let extension = match result {
            Ok(extension) => extension,
            Err(error) => return self.report(error.message),
        };
        let Some(entry) = self.registry.entry_mut(id) else {
            return;
        };
        // Deactivated while it reloaded.
        if entry.extension.is_none() {
            return;
        }
        if let Some(card) = self.cards.iter_mut().find(|c| c.id == id) {
            card.files = extension.file_reader();
            card.widgets.images = None;
        }
        entry.extension = Some(extension);
        cx.notify();
    }

    /// Sends the action's event; the card's next notice becomes the result line.
    pub fn run_setting_action(&mut self, id: &str, action: &str, cx: &mut Context<Self>) {
        let Some(card) = self.cards.iter().find(|c| c.id == id) else {
            return;
        };
        let outbox = card.outbox();
        self.registry.expect_action(id, action);
        outbox.send(Event::SettingsAction(action.to_owned()), cx);
        cx.notify();
    }
}
