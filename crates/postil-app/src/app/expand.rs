//! Expanding a card to fill the canvas: size class events, topbar path and the side panel state.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString, Styled,
    Window, div, px,
};
use postil_host::{SidePanel, SizeClass};

use super::card::CardState;
use super::hub::Hub;
use crate::chrome::TopbarEvent;
use crate::panel::{PANEL_WIDTH, expanded_bounds};
use crate::theme;

impl Hub {
    pub fn expanded_id(&self) -> Option<&str> {
        self.expanded.as_deref()
    }

    /// Makes `id` fill the canvas; a card expanded before returns to its grid size.
    pub fn expand_card(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.organize
            || self.expanded.as_deref() == Some(id)
            || !self.cards.iter().any(|c| c.id == id)
        {
            return;
        }
        self.collapse_card(cx);
        self.expanded = Some(id.to_string());
        self.send_size_to(id, SizeClass::Expanded);
        self.refresh_chrome(cx);
        cx.notify();
    }

    pub fn collapse_card(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.expanded.take() else {
            return;
        };
        self.send_size_to(&id, SizeClass::Compact);
        self.refresh_chrome(cx);
        cx.notify();
    }

    pub fn toggle_expanded(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.expanded.as_deref() == Some(id) {
            return self.collapse_card(cx);
        }
        self.expand_card(id, cx);
    }

    pub(super) fn size_class(&self, id: &str) -> SizeClass {
        match self.expanded.as_deref() == Some(id) {
            true => SizeClass::Expanded,
            false => SizeClass::Compact,
        }
    }

    fn send_size_to(&self, id: &str, class: SizeClass) {
        if let Some(card) = self.cards.iter().find(|c| c.id == id) {
            card.send_size(class);
        }
    }

    pub fn sidebar_collapsed(&self, id: &str) -> bool {
        self.registry
            .prefs
            .sidebar_collapsed
            .iter()
            .any(|c| c == id)
    }

    /// Folds or unfolds the side panel of an extension; the choice is saved in `app.toml`.
    pub fn set_sidebar_collapsed(&mut self, id: &str, collapsed: bool, cx: &mut Context<Self>) {
        if self.sidebar_collapsed(id) == collapsed {
            return;
        }
        let folded = &mut self.registry.prefs.sidebar_collapsed;
        match collapsed {
            true => folded.push(id.to_owned()),
            false => folded.retain(|c| c != id),
        }
        self.persist_prefs();
        self.refresh_chrome(cx);
        cx.notify();
    }

    pub fn expanded_card(&self) -> Option<&CardState> {
        self.cards
            .iter()
            .find(|c| Some(&c.id) == self.expanded.as_ref())
    }

    /// The expanded card and the side panel it currently sends, folded or not.
    pub fn expanded_panel(&self) -> Option<(&CardState, &SidePanel)> {
        let card = self.expanded_card()?;
        Some((card, card.side_panel()?))
    }

    /// The topbar shows the path of the expanded card and the panel toggle when it has a panel.
    pub(super) fn refresh_chrome(&self, cx: &mut Context<Self>) {
        let path: Option<SharedString> = self
            .expanded_card()
            .map(|card| format!("Hub › {}", card.display_title()).into());
        let toggle = self
            .expanded_panel()
            .map(|(card, _)| !self.sidebar_collapsed(&card.id));
        self.topbar.update(cx, |topbar, cx| {
            topbar.set_path(path, cx);
            topbar.set_panel_toggle(toggle, cx);
        });
    }

    pub(super) fn listen_to_topbar(&mut self, window: &Window, cx: &mut Context<Self>) {
        let topbar = self.topbar.clone();
        cx.subscribe_in(
            &topbar,
            window,
            |hub, _, event: &TopbarEvent, window, cx| match event {
                TopbarEvent::TogglePanel => hub.toggle_expanded_sidebar(cx),
                // The platform close skips `on_should_close`, so the edits still held by the
                // editors are sent first.
                TopbarEvent::Close => {
                    hub.flush_documents(cx);
                    hub.window_actions().close(window);
                }
            },
        )
        .detach();
    }

    fn toggle_expanded_sidebar(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.expanded.clone() else {
            return;
        };
        let collapsed = self.sidebar_collapsed(&id);
        self.set_sidebar_collapsed(&id, !collapsed, cx);
    }

    /// The canvas of an expanded card: an overlay under the topbar with the side panel (when
    /// open) and the card filling the rest.
    pub(super) fn render_expanded(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let card = self.expanded_card()?;
        let panel = self
            .expanded_panel()
            .filter(|(card, _)| !self.sidebar_collapsed(&card.id));
        let viewport = window.viewport_size();
        let viewport = (f32::from(viewport.width), f32::from(viewport.height));
        let panel_width = panel.map_or(0.0, |_| PANEL_WIDTH);
        let bounds = expanded_bounds(viewport, panel_width);
        let panel = panel.map(|(card, panel)| self.render_side_panel(card, panel, cx));
        Some(
            div()
                .id("expanded-canvas")
                .absolute()
                .top(px(theme::TOPBAR_HEIGHT))
                .left_0()
                .right_0()
                .bottom_0()
                .occlude()
                .flex()
                .bg(theme::background())
                .children(panel)
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w(px(0.0))
                        .child(self.render_card(card, bounds, cx)),
                )
                .into_any_element(),
        )
    }
}
