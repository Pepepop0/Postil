//! One card: title bar (drag to move), body and the resize handle.

use super::card::CardState;
use super::header::collapse_on_escape;
use super::hub::{DragStart, Hub};
use crate::grid::{DragKind, PixelRect};
use crate::icons::{Icon, icon};
use crate::organize;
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
        let (fill, outline) = self.card_colors(card);
        let shortcuts = card
            .last_good
            .as_ref()
            .map(|last| last.shortcuts.clone())
            .unwrap_or_default();
        let toggle = card.last_good.as_ref().and_then(toggle_action);
        let expanded = self.expanded.as_deref() == Some(card.id.as_str());
        let organizing = self.organize;
        let dragging = self.dragging(&card.id);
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
            .when(organizing && !dragging, |el| el.border_dashed())
            .rounded(px(theme::RADIUS_CARD))
            .overflow_hidden()
            .when_some(card.focus.as_ref(), |el, focus| el.track_focus(focus))
            .when(!organizing, |el| {
                el.on_mouse_down(MouseButton::Left, focus_on_click(card.focus.clone()))
            })
            .when(
                !organizing && (!shortcuts.is_empty() || toggle.is_some()),
                |el| {
                    el.on_key_down(shortcut_listener(
                        CardKeys { shortcuts, toggle },
                        card.outbox(),
                    ))
                },
            )
            .when(expanded, |el| {
                el.on_key_down(cx.listener(collapse_on_escape))
            })
            .child(self.title_bar(card, dragging, cx))
            .child(self.card_content(card, bounds.width, dragging, cx))
            .children(self.notice_toast(card, cx).filter(|_| !organizing))
            .children(organizing.then(|| self.resize_handle(card, cx)))
            .into_any_element()
    }

    /// Surface fill and outline: danger while the card is in error; in organize mode accent,
    /// or danger while a drag would end on a taken area.
    fn card_colors(&self, card: &CardState) -> (Rgba, Rgba) {
        let (fill, outline) = match card.error {
            Some(_) => (theme::danger_fill(), theme::danger_border()),
            None => (theme::surface(), theme::border()),
        };
        match (self.organize, self.drop_blocked(&card.id)) {
            (false, _) => (fill, outline),
            (true, true) => (fill, theme::danger()),
            (true, false) => (fill, theme::accent()),
        }
    }

    /// The card body; in organize mode it is dimmed (unless dragged) and ignores the pointer.
    fn card_content(
        &self,
        card: &CardState,
        width: f32,
        dragging: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = self.card_body(card, width, cx);
        match self.organize {
            true => organize::inert(body, !dragging),
            false => body,
        }
    }

    fn title_bar(
        &self,
        card: &CardState,
        dragging: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = card.id.clone();
        div()
            .id(element_id("title", &card.id))
            .h(px(theme::CARD_HEADER_HEIGHT))
            .flex_shrink_0()
            .px(px(theme::CARD_HEADER_PAD_X))
            .flex()
            .items_center()
            .gap(px(theme::SPACE_8))
            .border_b_1()
            .border_color(theme::hairline())
            .text_size(px(theme::CARD_TITLE_SIZE))
            .font_weight(theme::WEIGHT_SEMIBOLD)
            .text_color(theme::text())
            .when(dragging, |bar| bar.bg(theme::tint(theme::accent(), 0.10)))
            .when(self.organize, |bar| {
                bar.cursor_move().on_mouse_down(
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
            })
            .child(icon(Icon::Puzzle, theme::ICON_SIZE).text_color(theme::muted()))
            .child(card.display_title().to_string())
            .child(self.header_controls(card, cx))
    }

    fn resize_handle(&self, card: &CardState, cx: &mut Context<Self>) -> impl IntoElement {
        let id = card.id.clone();
        organize::resize_handle()
            .id(element_id("resize", &card.id))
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
