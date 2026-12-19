//! One card: title bar (drag to move), body and the resize handle.

use super::card::CardState;
use super::hub::{DragStart, Hub};
use crate::grid::{DragKind, PixelRect, Rect};
use crate::render::{Outbox, matching_action};
use crate::theme;
use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, Context, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    Keystroke, MouseButton, MouseDownEvent, ParentElement, Rgba, SharedString, Styled, Window, div,
    px,
};
use postil_host::{Card, Component, Event, Shortcut};

impl Hub {
    pub fn render_card(
        &self,
        card: &CardState,
        bounds: PixelRect,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let accent = theme::card_accent(&card.id);
        let (fill, outline) = self.card_colors(card);
        let shortcuts = card
            .last_good
            .as_ref()
            .map(|last| last.shortcuts.clone())
            .unwrap_or_default();
        let toggle = card.last_good.as_ref().and_then(toggle_action);
        div()
            .id(element_id("card", &card.id))
            .absolute()
            .left(px(bounds.left))
            .top(px(bounds.top))
            .w(px(bounds.width))
            .h(px(bounds.height))
            .flex()
            .flex_col()
            .bg(fill)
            .border_1()
            .border_color(outline)
            .rounded(px(theme::RADIUS_CARD))
            .overflow_hidden()
            .when_some(card.focus.as_ref(), |el, focus| el.track_focus(focus))
            .on_mouse_down(MouseButton::Left, focus_on_click(card.focus.clone()))
            .when(!shortcuts.is_empty() || toggle.is_some(), |el| {
                el.on_key_down(shortcut_listener(
                    CardKeys { shortcuts, toggle },
                    card.outbox(),
                ))
            })
            .when(card.error.is_none(), |card_el| {
                card_el.child(div().absolute().size_full().bg(theme::tint(accent, 0.07)))
            })
            .child(accent_bar(accent))
            .child(self.title_bar(card, cx))
            .child(self.card_body(card, cx))
            .children(self.notice_toast(card, cx))
            .child(self.resize_handle(card, cx))
            .into_any_element()
    }

    /// Surface fill and outline: danger while the card is in error, accent or red while dragged.
    fn card_colors(&self, card: &CardState) -> (Rgba, Rgba) {
        let (fill, outline) = match card.error {
            Some(_) => (theme::danger_fill(), theme::danger_border()),
            None => (theme::surface(), theme::border()),
        };
        if !self.moving(&card.id) {
            return (fill, outline);
        }
        let blocked = !self.drop_is_free(&card.id);
        (
            fill,
            if blocked {
                theme::danger()
            } else {
                theme::accent()
            },
        )
    }

    fn title_bar(&self, card: &CardState, cx: &mut Context<Self>) -> impl IntoElement {
        let id = card.id.clone();
        div()
            .id(element_id("title", &card.id))
            .h(px(theme::TITLE_BAR_HEIGHT))
            .flex_shrink_0()
            .px(px(theme::CARD_PAD_X))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(theme::hairline())
            .text_size(px(theme::CARD_TITLE_SIZE))
            .font_weight(theme::WEIGHT_BOLD)
            .text_color(theme::text())
            .cursor_move()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |hub, event: &MouseDownEvent, _, cx| {
                    hub.begin_drag(
                        DragStart {
                            id: &id,
                            kind: DragKind::Move,
                            origin: event.position,
                        },
                        cx,
                    )
                }),
            )
            .child(card.display_title().to_string())
    }

    fn resize_handle(&self, card: &CardState, cx: &mut Context<Self>) -> impl IntoElement {
        let id = card.id.clone();
        div()
            .id(element_id("resize", &card.id))
            .absolute()
            .right_0()
            .bottom_0()
            .size(px(theme::RESIZE_HANDLE))
            .cursor_nwse_resize()
            .child(
                div()
                    .absolute()
                    .right(px(3.0))
                    .bottom(px(3.0))
                    .size(px(7.0))
                    .border_r_2()
                    .border_b_2()
                    .border_color(theme::grip()),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |hub, event: &MouseDownEvent, _, cx| {
                    hub.begin_drag(
                        DragStart {
                            id: &id,
                            kind: DragKind::Resize,
                            origin: event.position,
                        },
                        cx,
                    )
                }),
            )
    }

    /// Outline of the proposed size: accent when the drop is free, danger when it would collide.
    pub fn render_resize_ghost(&self, rect: Rect) -> AnyElement {
        let bounds = self.metrics.bounds(&rect);
        let free = self
            .active_drag
            .as_ref()
            .is_none_or(|active| self.grid.is_free(&active.drag.id, &rect));
        let color = if free {
            theme::accent()
        } else {
            theme::danger()
        };
        div()
            .absolute()
            .left(px(bounds.left))
            .top(px(bounds.top))
            .w(px(bounds.width))
            .h(px(bounds.height))
            .border_1()
            .border_color(color)
            .bg(theme::tint(color, 0.10))
            .rounded(px(theme::RADIUS_CARD))
            .into_any_element()
    }

    fn drop_is_free(&self, id: &str) -> bool {
        self.display_rect(id)
            .is_none_or(|rect| self.grid.is_free(id, &rect))
    }
}

fn accent_bar(accent: Rgba) -> impl IntoElement {
    div()
        .absolute()
        .left_0()
        .top(px(theme::CARD_PAD_Y))
        .bottom(px(theme::CARD_PAD_Y))
        .w(px(theme::ACCENT_BAR_WIDTH))
        .rounded(px(theme::RADIUS_BAR))
        .bg(accent)
}

pub(super) fn element_id(kind: &str, card_id: &str) -> SharedString {
    format!("{kind}-{card_id}").into()
}

/// Focuses the card unless a widget inside it (an editor) already took the click.
fn focus_on_click(
    focus: Option<FocusHandle>,
) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
    move |_, window, cx| {
        let Some(focus) = &focus else {
            return;
        };
        if !focus.contains_focused(window, cx) {
            window.focus(focus, cx);
        }
    }
}

/// What the card reacts to when it has focus.
struct CardKeys {
    shortcuts: Vec<Shortcut>,
    /// Action of the editable document, sent on Ctrl+E when only the card has focus.
    toggle: Option<String>,
}

impl CardKeys {
    fn action_for(&self, keystroke: &Keystroke) -> Option<String> {
        if let Some(action) = matching_action(&self.shortcuts, keystroke) {
            return Some(action.to_string());
        }
        let ctrl_e = keystroke.key == "e"
            && keystroke.modifiers.control
            && !keystroke.modifiers.shift
            && !keystroke.modifiers.alt;
        self.toggle.clone().filter(|_| ctrl_e)
    }
}

fn toggle_action(card: &Card) -> Option<String> {
    card.body.iter().find_map(|component| match component {
        Component::Markdown(doc) if doc.editable => doc.toggle_action.clone(),
        _ => None,
    })
}

/// Fires the matching action unless a focused text widget stopped the key.
fn shortcut_listener(
    keys: CardKeys,
    outbox: Outbox,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, _, cx| {
        let Some(action) = keys.action_for(&event.keystroke) else {
            return;
        };
        outbox.send(Event::Action(action), cx);
        cx.stop_propagation();
    }
}
