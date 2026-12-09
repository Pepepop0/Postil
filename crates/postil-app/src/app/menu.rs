//! The right-click menu of a list row.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseDownEvent, ParentElement, Pixels,
    Point, StatefulInteractiveElement, Styled, div, px,
};
use postil_host::{Button, Component, Event, Field};

use super::hub::Hub;
use crate::render::{DropHint, MenuRequest};
use crate::theme;

pub struct OpenMenu {
    card: String,
    item: String,
    buttons: Vec<Button>,
    position: Point<Pixels>,
}

impl Hub {
    pub fn open_menu(&mut self, card: &str, request: MenuRequest, cx: &mut Context<Self>) {
        let Some(state) = self.cards.iter().find(|c| c.id == card) else {
            return;
        };
        let item =
            state
                .last_good
                .as_ref()
                .and_then(|last| match last.body.get(request.component)? {
                    Component::Items(spec) => spec.items.get(request.item),
                    _ => None,
                });
        let Some(item) = item.filter(|item| !item.menu.is_empty()) else {
            return;
        };
        self.menu = Some(OpenMenu {
            card: card.to_string(),
            item: item.id.clone(),
            buttons: item.menu.clone(),
            position: request.position,
        });
        cx.notify();
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    fn choose_menu_entry(&mut self, entry: usize, cx: &mut Context<Self>) {
        let Some(menu) = self.menu.take() else {
            return;
        };
        let outbox = self
            .cards
            .iter()
            .find(|c| c.id == menu.card)
            .map(|c| c.outbox());
        if let (Some(outbox), Some(button)) = (outbox, menu.buttons.get(entry)) {
            let chosen = Field {
                name: menu.item.clone(),
                value: button.id.clone(),
            };
            outbox.send(Event::ItemMenu(chosen), cx);
        }
        cx.notify();
    }

    pub fn set_drop_hint(&mut self, card: &str, hint: DropHint, cx: &mut Context<Self>) {
        let next = Some((card.to_string(), hint));
        if self.drop_hint == next {
            return;
        }
        self.drop_hint = next;
        cx.notify();
    }

    pub fn take_drop_hint(
        &mut self,
        card: &str,
        target: &str,
    ) -> Option<postil_host::DropPosition> {
        let (owner, hint) = self.drop_hint.take()?;
        (owner == card && hint.target == target).then_some(hint.position)
    }

    pub fn render_menu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.menu.as_ref()?;
        let entries = menu.buttons.iter().enumerate().map(|(i, button)| {
            let accent = button.color.as_deref().and_then(theme::palette_color);
            div()
                .id(("menu-entry", i))
                .flex()
                .items_center()
                .gap_2()
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(theme::RADIUS_CONTROL))
                .text_size(px(theme::TEXT_SIZE))
                .cursor_pointer()
                .hover(|style| style.bg(theme::hover()))
                .on_click(cx.listener(move |hub, _, _, cx| hub.choose_menu_entry(i, cx)))
                .children(accent.map(|c| div().size(px(8.0)).rounded_full().bg(c)))
                .child(button.label.clone())
        });
        Some(
            div()
                .id("row-menu")
                .absolute()
                .left(menu.position.x)
                .top(menu.position.y)
                .w(px(theme::MENU_WIDTH))
                .p(px(4.0))
                .flex()
                .flex_col()
                .rounded(px(theme::RADIUS_CARD))
                .bg(theme::menu_background())
                .border_1()
                .border_color(theme::border())
                .text_color(theme::text())
                .on_mouse_down_out(cx.listener(|hub, _: &MouseDownEvent, _, cx| hub.close_menu(cx)))
                .children(entries)
                .into_any_element(),
        )
    }
}
