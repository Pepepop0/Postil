//! The left column: title, search, the page list and the footer.

use gpui::prelude::FluentBuilder;
use gpui::{
    App, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString, Stateful,
    StatefulInteractiveElement, Styled, div, px,
};

use super::search::matches;
use super::view::SettingsView;
use crate::app::Hub;
use crate::icons::{Icon, icon};
use crate::theme;

pub const NAV_WIDTH: f32 = 216.0;
const ITEM_HEIGHT: f32 = 26.0;
const NAV_ICON_SIZE: f32 = 13.0;
const SETTINGS_FILE: &str = "app.toml";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    General,
    Extensions,
    /// The settings of the extension with this id.
    Extension(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavItem {
    pub page: Page,
    pub label: String,
    pub icon: Icon,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavGroup {
    pub label: &'static str,
    pub items: Vec<NavItem>,
}

/// The groups of the list with the pages whose name matches `query`; empty groups are left out.
pub fn nav_groups(hub: &Hub, query: &str) -> Vec<NavGroup> {
    let app = vec![
        NavItem {
            page: Page::General,
            label: "Geral".to_owned(),
            icon: Icon::Settings,
        },
        NavItem {
            page: Page::Extensions,
            label: "Extensões".to_owned(),
            icon: Icon::Puzzle,
        },
    ];
    let extensions = hub.registry.entries.iter().map(|entry| NavItem {
        page: Page::Extension(entry.id.clone()),
        label: entry.title().to_owned(),
        icon: Icon::named(entry.icon()).unwrap_or(Icon::Puzzle),
    });
    let groups = [
        NavGroup {
            label: "App",
            items: app,
        },
        NavGroup {
            label: "Extensões",
            items: extensions.collect(),
        },
    ];
    let visible = |group: NavGroup| {
        let items = (group.items.into_iter())
            .filter(|item| matches(query, &[&item.label]))
            .collect::<Vec<_>>();
        NavGroup { items, ..group }
    };
    groups
        .into_iter()
        .map(visible)
        .filter(|group| !group.items.is_empty())
        .collect()
}

impl SettingsView {
    /// The names in the list now, in order.
    pub fn nav_labels(&self, cx: &App) -> Vec<String> {
        let Some(hub) = self.hub.upgrade() else {
            return Vec::new();
        };
        let groups = nav_groups(hub.read(cx), &self.query);
        groups
            .into_iter()
            .flat_map(|g| g.items)
            .map(|i| i.label)
            .collect()
    }

    pub(super) fn nav(&self, cx: &mut Context<Self>) -> Div {
        let groups = match self.hub.upgrade() {
            Some(hub) => nav_groups(hub.read(cx), &self.query),
            None => Vec::new(),
        };
        let mut elements = Vec::new();
        for group in groups {
            elements.push(self.nav_group(group, cx));
        }
        div()
            .w(px(NAV_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .px(px(theme::SPACE_12))
            .bg(theme::bg_nav())
            .border_r_1()
            .border_color(theme::border())
            .child(nav_title())
            .child(div().pb(px(theme::SPACE_8)).child(self.search.clone()))
            .child(div().flex_1().flex().flex_col().children(elements))
            .child(nav_footer())
    }

    fn nav_group(&self, group: NavGroup, cx: &mut Context<Self>) -> Div {
        let mut items = Vec::new();
        for item in group.items {
            items.push(self.nav_item(item, cx));
        }
        div()
            .pt(px(theme::SPACE_12))
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_2))
            .child(
                div()
                    .px(px(theme::SPACE_8))
                    .pb(px(theme::SPACE_4))
                    .text_size(px(theme::META_TEXT_SIZE))
                    .text_color(theme::text_3())
                    .child(group.label),
            )
            .children(items)
    }

    fn nav_item(&self, item: NavItem, cx: &mut Context<Self>) -> Stateful<Div> {
        let current = self.page == item.page;
        let id = SharedString::from(format!("settings-nav-{:?}", item.page));
        let page = item.page;
        div()
            .id(id)
            .h(px(ITEM_HEIGHT))
            .px(px(theme::SPACE_8))
            .flex()
            .items_center()
            .gap(px(theme::SPACE_8))
            .rounded(px(theme::RADIUS_CHIP))
            .border_1()
            .border_color(gpui::transparent_black())
            .text_size(px(theme::SMALL_TEXT_SIZE))
            .cursor_pointer()
            .when(current, |el| {
                el.bg(theme::state_active())
                    .border_color(theme::border_strong())
                    .text_color(theme::text_1())
            })
            .when(!current, |el| {
                el.text_color(theme::text_2())
                    .hover(|style| style.bg(theme::state_hover()))
            })
            .on_click(
                cx.listener(move |view, _, window, cx| view.show_page(page.clone(), window, cx)),
            )
            .child(icon(
                item.icon,
                NAV_ICON_SIZE,
                if current {
                    theme::text_1()
                } else {
                    theme::text_2()
                },
            ))
            .child(div().truncate().child(item.label))
    }
}

fn nav_title() -> impl IntoElement {
    div()
        .h(px(52.0))
        .px(px(theme::SPACE_8))
        .flex()
        .items_center()
        .gap(px(theme::SPACE_8))
        .text_size(px(theme::TEXT_SIZE))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(theme::text_1())
        .child(icon(
            Icon::Settings,
            theme::ICON_SIZE_TOPBAR,
            theme::text_2(),
        ))
        .child("Configurações")
}

fn nav_footer() -> impl IntoElement {
    div()
        .h(px(36.0))
        .px(px(theme::SPACE_8))
        .flex()
        .items_center()
        .justify_between()
        .text_size(px(theme::META_TEXT_SIZE))
        .text_color(theme::text_4())
        .child(format!("v{}", env!("CARGO_PKG_VERSION")))
        .child(SETTINGS_FILE)
}
