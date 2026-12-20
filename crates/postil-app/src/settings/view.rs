//! The dialog content: the navigation on the left and the current page on the right.

use gpui::{
    AnyView, AppContext, Context, Entity, EventEmitter, InteractiveElement, IntoElement,
    ParentElement, Render, ScrollHandle, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::extension_page::ExtensionPage;
use super::extensions::{ExtensionsEvent, ExtensionsPage};
use super::general::{GeneralInit, GeneralPage};
use super::nav::Page;
use super::page::PAGE_MARGIN;
use crate::app::Hub;
use crate::icons::{Icon, icon};
use crate::theme;
use crate::widgets::{TextField, TextFieldEvent, scrollbar};

const SEARCH_HEIGHT: f32 = 28.0;
const CLOSE_SIZE: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsEvent {
    /// The user pressed the close button; the dialog around the view closes itself.
    Close,
}

pub struct SettingsView {
    pub(super) hub: gpui::WeakEntity<Hub>,
    pub(super) page: Page,
    pub(super) query: String,
    pub(super) search: Entity<TextField>,
    general: Entity<GeneralPage>,
    extensions: Entity<ExtensionsPage>,
    extension: Option<Entity<ExtensionPage>>,
    scroll: ScrollHandle,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl SettingsView {
    /// Opens on Geral. The hub is busy opening the dialog, so it hands over what Geral shows.
    pub fn new(
        hub: Entity<Hub>,
        init: GeneralInit,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            TextField::new("", window, cx)
                .with_placeholder("Buscar configurações")
                .with_height(SEARCH_HEIGHT)
        });
        cx.subscribe(&search, |view, _, event: &TextFieldEvent, cx| match event {
            TextFieldEvent::Changed(text) => view.set_query(text, cx),
            TextFieldEvent::Cancelled => cx.emit(SettingsEvent::Close),
            _ => {}
        })
        .detach();
        let general = cx.new(|cx| GeneralPage::new(hub.clone(), init, cx));
        let extensions = cx.new(|cx| ExtensionsPage::new(hub.clone(), cx));
        cx.subscribe_in(
            &extensions,
            window,
            |view, _, event: &ExtensionsEvent, window, cx| {
                let ExtensionsEvent::Configure(id) = event;
                view.show_page(Page::Extension(id.clone()), window, cx);
            },
        )
        .detach();
        Self {
            hub: hub.downgrade(),
            page: Page::General,
            query: String::new(),
            search,
            general,
            extensions,
            extension: None,
            scroll: ScrollHandle::new(),
        }
    }

    pub fn page(&self) -> &Page {
        &self.page
    }

    pub fn search_field(&self) -> &Entity<TextField> {
        &self.search
    }

    pub fn general_page(&self) -> &Entity<GeneralPage> {
        &self.general
    }

    pub fn extensions_page(&self) -> &Entity<ExtensionsPage> {
        &self.extensions
    }

    /// The page of the extension being shown, if any.
    pub fn extension_page(&self) -> Option<&Entity<ExtensionPage>> {
        self.extension.as_ref()
    }

    pub fn show_page(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        self.extension = match (&page, self.hub.upgrade()) {
            (Page::Extension(id), Some(hub)) => {
                let query = self.query.clone();
                Some(cx.new(|cx| ExtensionPage::new(hub, id, &query, window, cx)))
            }
            _ => None,
        };
        self.page = page;
        self.scroll.set_offset(gpui::point(px(0.0), px(0.0)));
        cx.notify();
    }

    pub fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        self.query = query.to_owned();
        self.general
            .update(cx, |page, cx| page.set_query(query, cx));
        self.extensions
            .update(cx, |page, cx| page.set_query(query, cx));
        if let Some(page) = &self.extension {
            page.update(cx, |page, cx| page.set_query(query, cx));
        }
        cx.notify();
    }

    fn current(&self) -> AnyView {
        match (&self.page, &self.extension) {
            (Page::Extension(_), Some(page)) => page.clone().into(),
            (Page::Extensions, _) => self.extensions.clone().into(),
            _ => self.general.clone().into(),
        }
    }

    fn close_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("settings-close")
            .absolute()
            .top(px(theme::SPACE_12))
            .right(px(theme::SPACE_12))
            .size(px(CLOSE_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(theme::RADIUS_CHIP))
            .cursor_pointer()
            .hover(|style| style.bg(theme::state_hover()))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsEvent::Close)))
            .child(icon(Icon::X, theme::ICON_SIZE_TOPBAR).text_color(theme::text_2()))
    }
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().child(self.nav(cx)).child(
            div()
                .relative()
                .flex_1()
                .h_full()
                .min_w(px(0.0))
                .child(
                    div()
                        .id("settings-page")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .px(px(PAGE_MARGIN))
                        .child(self.current()),
                )
                .child(scrollbar("settings-scroll", &self.scroll))
                .child(self.close_button(cx)),
        )
    }
}
