//! The bridge from rows in a card to hub state: context menu and drop indicator.

use gpui::{App, WeakEntity};
use postil_host::DropPosition;

use super::hub::Hub;
use crate::render::{CardUi, DropHint, MenuRequest};

pub struct HubUi {
    pub hub: WeakEntity<Hub>,
    pub card: String,
}

impl CardUi for HubUi {
    fn open_menu(&self, request: MenuRequest, cx: &mut App) {
        // An Err means the hub is gone: there is no window left to show a menu in.
        let _ = self
            .hub
            .update(cx, |hub, cx| hub.open_menu(&self.card, request, cx));
    }

    fn set_drop_hint(&self, hint: DropHint, cx: &mut App) {
        let _ = self
            .hub
            .update(cx, |hub, cx| hub.set_drop_hint(&self.card, hint, cx));
    }

    fn take_drop_hint(&self, target: &str, cx: &mut App) -> Option<DropPosition> {
        self.hub
            .update(cx, |hub, _| hub.take_drop_hint(&self.card, target))
            .ok()
            .flatten()
    }
}
