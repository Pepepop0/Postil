//! The toast a card shows after an update carried a notice: a few seconds, replaced by the next.

use std::time::Duration;

use gpui::{AnyElement, Context, IntoElement, ParentElement, Styled, div, px};
use postil_host::{Command, Event};

use super::card::CardState;
use super::frame::element_id;
use super::hub::Hub;
use crate::render::button;
use crate::theme;

/// How long a notice stays on screen.
pub const NOTICE_DURATION: Duration = Duration::from_secs(5);

impl Hub {
    /// Hides the notice `serial` of `card` after `NOTICE_DURATION`, unless a newer one took over.
    pub(super) fn expire_notice_later(&self, card: String, serial: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_DURATION).await;
            // An Err means the hub is gone; there is nothing left to hide.
            let _ = this.update(cx, |hub, cx| hub.expire_notice(&card, serial, cx));
        })
        .detach();
    }

    fn expire_notice(&mut self, card: &str, serial: u64, cx: &mut Context<Self>) {
        let Some(state) = self.cards.iter_mut().find(|c| c.id == card) else {
            return;
        };
        if state.notice.as_ref().is_none_or(|n| n.serial != serial) {
            return;
        }
        state.notice = None;
        cx.notify();
    }

    /// Reloads the extension. A notice of the old run goes away: its action (an undo) is gone.
    pub(super) fn reload_card(&mut self, card: &str, cx: &mut Context<Self>) {
        let class = self.size_class(card);
        let Some(state) = self.cards.iter_mut().find(|c| c.id == card) else {
            return;
        };
        state.notice = None;
        if let Some(sink) = &state.sink {
            sink.send(Command::Reload);
        }
        // The reload runs `init` again; the extension must learn the size class after it.
        state.send_size(class);
        cx.notify();
    }

    /// The toast's button: reports the action and closes the toast.
    fn use_notice_action(&mut self, card: &str, cx: &mut Context<Self>) {
        let Some(state) = self.cards.iter_mut().find(|c| c.id == card) else {
            return;
        };
        let Some(action) = state.notice.take().and_then(|notice| notice.action) else {
            return;
        };
        state.outbox().send(Event::Action(action.id), cx);
        cx.notify();
    }

    pub fn notice_toast(&self, card: &CardState, cx: &mut Context<Self>) -> Option<AnyElement> {
        let notice = card.notice.as_ref()?;
        let owner = card.id.clone();
        let action = notice.action.as_ref().map(|action| {
            button(
                element_id("notice-action", &card.id),
                action.label.clone(),
                cx.listener(move |hub, _, _, cx| hub.use_notice_action(&owner, cx)),
            )
        });
        Some(
            div()
                .absolute()
                .left(px(theme::CARD_PAD_X))
                .right(px(theme::CARD_PAD_X))
                .bottom(px(theme::CARD_PAD_Y))
                .px(px(theme::ITEM_PAD_X))
                .py(px(6.0))
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(theme::RADIUS_CONTROL))
                .bg(theme::bg_popover())
                .border_1()
                .border_color(theme::border())
                .text_size(px(theme::TEXT_SIZE))
                .text_color(theme::text())
                .child(div().flex_1().min_w(px(0.0)).child(notice.text.clone()))
                .children(action)
                .into_any_element(),
        )
    }
}
