//! Activating and deactivating extensions: the card appears at a free slot or goes away,
//! remembering its slot, and the choice is saved.

use gpui::Context;
use postil_host::{LoadResult, SizeClass};

use super::card::CardState;
use super::hub::Hub;
use super::widgets;
use crate::grid::{DEFAULT_H, DEFAULT_W, Placement};

impl Hub {
    /// Turns an installed extension on or off. Activation loads it off the UI thread; a load
    /// failure keeps it active with an error card.
    pub fn set_extension_active(&mut self, id: &str, active: bool, cx: &mut Context<Self>) {
        match active {
            true => self.activate(id, cx),
            false => self.deactivate(id, cx),
        }
    }

    /// Activates the installed extensions the preset lists; the others are skipped.
    pub fn apply_preset(&mut self, preset: &str, cx: &mut Context<Self>) {
        let Some(preset) = self.registry.presets.iter().find(|p| p.id == preset) else {
            return;
        };
        let ids = preset.extensions.clone();
        for id in ids {
            self.activate(&id, cx);
        }
    }

    fn activate(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.registry.entry(id).is_none() || self.cards.iter().any(|card| card.id == id) {
            return;
        }
        if !self.registry.is_active(id) {
            self.registry.active.push(id.to_owned());
            self.persist_active();
        }
        if self.registry.loading.iter().any(|loading| loading == id) {
            return;
        }
        let Some(loader) = self.registry.loader(id) else {
            return;
        };
        self.registry.loading.push(id.to_owned());
        let id = id.to_owned();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { loader.load() })
                .await;
            // An Err means the hub is gone.
            let _ = this.update(cx, |hub, cx| hub.finish_activation(&id, result, cx));
        })
        .detach();
    }

    fn finish_activation(&mut self, id: &str, result: LoadResult, cx: &mut Context<Self>) {
        self.registry.loading.retain(|loading| loading != id);
        // Deactivated while it loaded: the loaded copy is simply dropped.
        if !self.registry.is_active(id) {
            return cx.notify();
        }
        let card = self.registry.run_card(id, result);
        self.show_card(card, cx);
        self.request_settings(id, cx);
    }

    /// Gives the card its slot: the one it had when it was deactivated if free, else the first
    /// free spot with the size it had, else the first free spot with the default size.
    pub fn show_card(&mut self, mut card: CardState, cx: &mut Context<Self>) {
        card.focus = Some(cx.focus_handle());
        card.send_size(SizeClass::Compact);
        let id = card.id.clone();
        let stored = self.registry.hidden.iter().position(|slot| slot.id == id);
        let stored = stored.map(|ix| self.registry.hidden.remove(ix));
        match stored {
            Some(slot) => self
                .grid
                .place_at(&id, slot.rect())
                .or_else(|| self.grid.place_in_view(&id, (slot.w, slot.h))),
            None => self.grid.place_in_view(&id, (DEFAULT_W, DEFAULT_H)),
        };
        self.cards.push(card);
        self.persist_layout();
        cx.notify();
    }

    fn deactivate(&mut self, id: &str, cx: &mut Context<Self>) {
        self.registry.active.retain(|active| active != id);
        self.registry.missing.retain(|missing| missing != id);
        self.registry.duplicated.retain(|repeated| repeated != id);
        self.persist_active();
        if let Some(entry) = self.registry.entry_mut(id) {
            entry.extension = None;
            entry.spec = None;
            entry.load_error = None;
        }
        if let Some(ix) = self.cards.iter().position(|card| card.id == id) {
            self.hide_card(ix, cx);
        }
        self.refresh_chrome(cx);
        cx.notify();
    }

    /// Drops the card (and with it the worker) but keeps its slot in the layout.
    fn hide_card(&mut self, ix: usize, cx: &mut Context<Self>) {
        let card = self.cards.remove(ix);
        // Edits the editors still hold reach the extension before it stops.
        widgets::flush_documents(&card, cx);
        if self
            .active_drag
            .as_ref()
            .is_some_and(|a| a.drag.id == card.id)
        {
            self.active_drag = None;
        }
        if self.expanded.as_deref() == Some(card.id.as_str()) {
            self.expanded = None;
        }
        if let Some(rect) = self.grid.remove(&card.id) {
            self.registry.hidden.retain(|slot| slot.id != card.id);
            self.registry.hidden.push(Placement::hidden(&card.id, rect));
        }
        self.persist_layout();
    }
}
