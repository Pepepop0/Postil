//! The card header controls that expand a card to the canvas and bring it back.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::card::CardState;
use super::frame::element_id;
use super::hub::Hub;
use crate::icons::{Icon, icon};
use crate::organize::drag_icon;
use crate::theme;
use crate::widgets::TooltipExt;

const BUTTON_SIZE: f32 = 24.0;
const EXPAND_HINT: &str = "Expandir";
const COLLAPSE_HINT: &str = "Recolher";

impl Hub {
    /// Right end of the title bar: expand button, or the Esc hint and the collapse button;
    /// in organize mode only the drag icon.
    pub(super) fn header_controls(&self, card: &CardState, cx: &mut Context<Self>) -> AnyElement {
        if self.organize {
            return div().ml_auto().child(drag_icon()).into_any_element();
        }
        let expanded = self.expanded.as_deref() == Some(card.id.as_str());
        let (glyph, hint) = match expanded {
            true => (Icon::Collapse, COLLAPSE_HINT),
            false => (Icon::Expand, EXPAND_HINT),
        };
        let id = card.id.clone();
        let toggle = div()
            .id(element_id("expand", &card.id))
            .size(px(BUTTON_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .text_color(theme::text_3())
            .cursor_pointer()
            .hover(|style| style.bg(theme::state_hover()))
            .tooltip_text(hint)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |hub, _, _, cx| hub.toggle_expanded(&id, cx)))
            .child(icon(glyph, 15.0, theme::text_3()));
        div()
            .ml_auto()
            .flex()
            .items_center()
            .gap(px(theme::SPACE_8))
            .children(expanded.then(esc_chip))
            .child(toggle)
            .into_any_element()
    }
}

fn esc_chip() -> impl IntoElement {
    div()
        .px(px(theme::SPACE_6))
        .h(px(17.0))
        .flex()
        .items_center()
        .rounded(px(theme::RADIUS_BADGE))
        .bg(theme::state_hover())
        .border_1()
        .border_color(theme::border())
        .text_size(px(10.5))
        .font_weight(theme::WEIGHT_MEDIUM)
        .text_color(theme::text_3())
        .child("Esc")
}

/// Esc brings an expanded card back to the grid, wherever the focus is under the hub.
pub(super) fn collapse_on_escape(
    hub: &mut Hub,
    event: &KeyDownEvent,
    _: &mut Window,
    cx: &mut Context<Hub>,
) {
    if event.keystroke.key != "escape" || event.keystroke.modifiers.modified() || hub.modal_open() {
        return;
    }
    hub.collapse_card(cx);
}
