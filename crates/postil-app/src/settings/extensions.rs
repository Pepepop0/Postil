//! Settings › Extensões: one row per extension with its status and switch, and the presets.

use std::collections::HashMap;

use gpui::{
    AnyElement, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, WeakEntity, Window, div, px,
};

use super::page::{RowText, note, outline_button, row, row_with_icon, section, status, title};
use super::search::matches;
use super::status::{ExtRow, extension_rows};
use crate::app::Hub;
use crate::icons::{Icon, icon};
use crate::state::Preset;
use crate::theme;
use crate::widgets::{Switch, SwitchEvent};

const STATUS_WIDTH: f32 = 120.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtensionsEvent {
    /// The user wants the settings page of this extension.
    Configure(String),
}

pub struct ExtensionsPage {
    hub: WeakEntity<Hub>,
    switches: HashMap<String, Entity<Switch>>,
    query: String,
    subscriptions: Vec<Subscription>,
}

impl EventEmitter<ExtensionsEvent> for ExtensionsPage {}

impl ExtensionsPage {
    pub fn new(hub: Entity<Hub>, cx: &mut Context<Self>) -> Self {
        // Extensions come and go and load in the background: redraw when the hub changes.
        let follow = cx.observe(&hub, |_, _, cx| cx.notify());
        Self {
            hub: hub.downgrade(),
            switches: HashMap::new(),
            query: String::new(),
            subscriptions: vec![follow],
        }
    }

    pub fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        self.query = query.to_owned();
        cx.notify();
    }

    /// What the `Configurar` button does.
    pub fn configure(&mut self, id: &str, cx: &mut Context<Self>) {
        cx.emit(ExtensionsEvent::Configure(id.to_owned()));
    }

    /// What a preset button does.
    pub fn apply_preset(&mut self, preset: &str, cx: &mut Context<Self>) {
        if let Some(hub) = self.hub.upgrade() {
            hub.update(cx, |hub, cx| hub.apply_preset(preset, cx));
        }
    }

    fn toggle(&mut self, id: &str, on: bool, cx: &mut Context<Self>) {
        if let Some(hub) = self.hub.upgrade() {
            hub.update(cx, |hub, cx| hub.set_extension_active(id, on, cx));
        }
    }

    fn switch_for(&mut self, id: &str, on: bool, cx: &mut Context<Self>) -> Entity<Switch> {
        if let Some(switch) = self.switches.get(id) {
            let differs = switch.read(cx).is_on() != on;
            if differs {
                switch.update(cx, |switch, cx| switch.set_on(on, cx));
            }
            return switch.clone();
        }
        let switch = cx.new(|cx| Switch::new(on, cx));
        let key = id.to_owned();
        let toggled = cx.subscribe(&switch, move |page, _, event: &SwitchEvent, cx| {
            let SwitchEvent::Toggled(on) = *event;
            page.toggle(&key, on, cx);
        });
        self.subscriptions.push(toggled);
        self.switches.insert(id.to_owned(), switch.clone());
        switch
    }

    fn extension_row(&mut self, ext: ExtRow, cx: &mut Context<Self>) -> AnyElement {
        let mut text = RowText::new(ext.title.clone(), ext.description.clone());
        text.error = ext.status.message.clone().map(SharedString::from);
        let lead = icon(
            Icon::named(&ext.icon).unwrap_or(Icon::Puzzle),
            theme::ICON_SIZE,
        )
        .text_color(theme::text_2());
        let mut controls = div()
            .flex()
            .items_center()
            .gap(px(theme::SPACE_12))
            .child(div().w(px(STATUS_WIDTH)).child(status(&ext.status)));
        if ext.installed {
            let id = ext.id.clone();
            controls = controls.child(outline_button(
                SharedString::from(format!("configure-{}", ext.id)),
                "Configurar",
                cx.listener(move |page, _, _, cx| page.configure(&id, cx)),
            ));
        }
        if ext.installed || ext.active {
            controls = controls.child(self.switch_for(&ext.id, ext.active, cx));
        }
        row_with_icon(lead, text, controls).into_any_element()
    }

    fn preset_buttons(&self, presets: &[Preset], cx: &mut Context<Self>) -> AnyElement {
        let buttons = presets.iter().map(|preset| {
            let id = preset.id.clone();
            outline_button(
                SharedString::from(format!("preset-{}", preset.id)),
                preset.label.clone(),
                cx.listener(move |page, _, _, cx| page.apply_preset(&id, cx)),
            )
        });
        let text = RowText::new(
            "Atalhos",
            "Ativa de uma vez as extensões do perfil que estiverem instaladas",
        );
        let controls = div().flex().gap(px(theme::SPACE_8)).children(buttons);
        row(text, controls).into_any_element()
    }
}

impl Render for ExtensionsPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(hub) = self.hub.upgrade() else {
            return div();
        };
        let (rows, warnings, presets) = {
            let hub = hub.read(cx);
            (
                extension_rows(hub),
                hub.registry.warnings.clone(),
                hub.registry.presets.clone(),
            )
        };
        let query = self.query.clone();
        let visible = rows
            .into_iter()
            .filter(|ext| matches(&query, &[&ext.title, &ext.description]));
        let rows: Vec<AnyElement> = visible.map(|ext| self.extension_row(ext, cx)).collect();
        let mut page = div()
            .pb(px(theme::SPACE_24))
            .child(title("Extensões", None));
        for warning in warnings {
            page = page.child(note(warning, theme::warn()));
        }
        if !rows.is_empty() {
            page = page.child(section("Instaladas", rows));
        } else if query.is_empty() {
            page = page.child(note(
                "Nenhuma extensão na pasta de extensões.",
                theme::text_3(),
            ));
        }
        if matches(&query, &["Presets", "Atalhos"]) {
            let buttons = self.preset_buttons(&presets, cx);
            page = page.child(section("Presets", vec![buttons]));
        }
        page
    }
}
