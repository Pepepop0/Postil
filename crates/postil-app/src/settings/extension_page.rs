//! Settings › <extension>: the sections and rows the extension's settings spec describes.

use std::collections::HashMap;

use gpui::{
    AnyElement, App, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled,
    Subscription, WeakEntity, Window, div, px,
};
use postil_host::{Field, SecretState, Section, SettingKind};

use super::page::{note, section, status, title};
use super::row::{RowEvent, RowInit, SettingRow};
use super::search::matches;
use super::status::status_of;
use crate::app::{Entry, Hub};
use crate::theme;

struct Block {
    label: String,
    rows: Vec<Entity<SettingRow>>,
}

pub struct ExtensionPage {
    hub: WeakEntity<Hub>,
    id: String,
    /// The sections the rows were built from: rows are rebuilt only when they change.
    built: Option<Vec<Section>>,
    blocks: Vec<Block>,
    query: String,
    subscriptions: Vec<Subscription>,
    _follow: Subscription,
}

impl ExtensionPage {
    pub fn new(
        hub: Entity<Hub>,
        id: &str,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let follow = cx.observe_in(&hub, window, |page, _, window, cx| page.sync(window, cx));
        let mut page = Self {
            hub: hub.downgrade(),
            id: id.to_owned(),
            built: None,
            blocks: Vec::new(),
            query: query.to_owned(),
            subscriptions: Vec::new(),
            _follow: follow,
        };
        page.sync(window, cx);
        page
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        self.query = query.to_owned();
        cx.notify();
    }

    /// The row of the setting `key`, once the spec has arrived.
    pub fn row(&self, key: &str, cx: &App) -> Option<Entity<SettingRow>> {
        let mut rows = self.blocks.iter().flat_map(|block| &block.rows);
        rows.find(|row| row.read(cx).key() == key).cloned()
    }

    /// Brings the rows in line with the registry: new sections rebuild them, action results
    /// are refreshed.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hub) = self.hub.upgrade() else {
            return;
        };
        let sections = {
            let hub = hub.read(cx);
            match hub.registry.entry(&self.id).map(|entry| &entry.spec) {
                Some(Some(Ok(spec))) => Some(spec.sections.clone()),
                _ => None,
            }
        };
        let Some(sections) = sections else {
            cx.notify();
            return;
        };
        if self.built.as_ref() != Some(&sections) {
            self.rebuild(sections, &hub, window, cx);
        }
        self.show_action_results(&hub, cx);
        cx.notify();
    }

    fn rebuild(
        &mut self,
        sections: Vec<Section>,
        hub: &Entity<Hub>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kept = self.committed_values(cx);
        self.subscriptions.clear();
        let mut blocks = Vec::new();
        for section in &sections {
            let mut rows = Vec::new();
            for setting in &section.settings {
                let init = {
                    let hub = hub.read(cx);
                    let entry = hub.registry.entry(&self.id);
                    row_init(setting, entry, kept.get(&setting.key))
                };
                let row = cx.new(|cx| SettingRow::new(init, window, cx));
                let events =
                    cx.subscribe_in(&row, window, |page, row, event: &RowEvent, window, cx| {
                        page.on_row(row, event, window, cx)
                    });
                self.subscriptions.push(events);
                rows.push(row);
            }
            blocks.push(Block {
                label: section.label.clone(),
                rows,
            });
        }
        self.blocks = blocks;
        self.built = Some(sections);
    }

    /// What the current rows hold as stored: a rebuild keeps it over the (maybe stale) config.
    fn committed_values(&self, cx: &App) -> HashMap<String, String> {
        let rows = self.blocks.iter().flat_map(|block| &block.rows);
        let pairs = rows.map(|row| {
            let row = row.read(cx);
            (row.key().to_owned(), row.committed().to_owned())
        });
        pairs.collect()
    }

    fn show_action_results(&self, hub: &Entity<Hub>, cx: &mut Context<Self>) {
        for block in &self.blocks {
            for row in &block.rows {
                let SettingKind::Action(action) = &row.read(cx).setting().kind else {
                    continue;
                };
                let result = hub.read(cx).registry.action_result(&self.id, &action.id);
                let result = result.map(str::to_owned);
                row.update(cx, |row, cx| row.set_result(result.as_deref(), cx));
            }
        }
    }

    fn on_row(
        &mut self,
        row: &Entity<SettingRow>,
        event: &RowEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(hub) = self.hub.upgrade() else {
            return;
        };
        match event {
            RowEvent::Commit { key, value } => {
                let id = self.id.clone();
                let result = hub.update(cx, |hub, cx| hub.commit_setting(&id, key, value, cx));
                let secret = self.secret_state(&hub, key, cx);
                row.update(cx, |row, cx| row.finish(result, secret, window, cx));
            }
            RowEvent::Action(action) => {
                let id = self.id.clone();
                hub.update(cx, |hub, cx| hub.run_setting_action(&id, action, cx));
            }
        }
    }

    fn secret_state(&self, hub: &Entity<Hub>, key: &str, cx: &App) -> Option<SecretState> {
        let entry = hub.read(cx).registry.entry(&self.id)?;
        Some(entry.extension.as_ref()?.secret_state(key))
    }

    fn body(&self, entry: &Entry, active: bool, cx: &App) -> Vec<AnyElement> {
        let say = |text: String, color| vec![note(text, color).into_any_element()];
        if let Err(message) = &entry.manifest {
            return say(message.clone(), theme::err());
        }
        if !active {
            return say(
                "Ative a extensão em Extensões para configurá-la.".to_owned(),
                theme::text_3(),
            );
        }
        if let Some(message) = &entry.load_error {
            return say(message.clone(), theme::err());
        }
        match &entry.spec {
            None => say("Carregando…".to_owned(), theme::text_3()),
            Some(Err(message)) => say(message.clone(), theme::err()),
            Some(Ok(_)) => self.blocks(cx),
        }
    }

    fn blocks(&self, cx: &App) -> Vec<AnyElement> {
        let blocks = self.blocks.iter().filter_map(|block| {
            let rows: Vec<AnyElement> = (block.rows.iter())
                .filter(|row| self.visible(row, cx))
                .map(|row| row.clone().into_any_element())
                .collect();
            (!rows.is_empty()).then(|| section(block.label.clone(), rows).into_any_element())
        });
        blocks.collect()
    }

    fn visible(&self, row: &Entity<SettingRow>, cx: &App) -> bool {
        let setting = row.read(cx).setting();
        matches(&self.query, &[&setting.label, &setting.description])
    }
}

impl Render for ExtensionPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(hub) = self.hub.upgrade() else {
            return div();
        };
        let hub = hub.read(cx);
        let Some(entry) = hub.registry.entry(&self.id) else {
            return div().child(note("Extensão não encontrada.", theme::err()));
        };
        let active = hub.registry.is_active(&self.id);
        let card_error = hub.cards.iter().find(|c| c.id == self.id);
        let card_error = card_error.and_then(|card| card.error.as_deref());
        let state = status_of(entry, active, card_error);
        div()
            .pb(px(theme::SPACE_24))
            .child(title(
                entry.title().to_owned(),
                Some(status(&state).into_any_element()),
            ))
            .children(self.body(entry, active, cx))
    }
}

/// What a row starts from: the stored value (or the default) and the state of a secret.
fn row_init(
    setting: &postil_host::Setting,
    entry: Option<&Entry>,
    kept: Option<&String>,
) -> RowInit {
    let extension = entry.and_then(|entry| entry.extension.as_ref());
    let configured = extension.and_then(|ext| field_value(&ext.config, &setting.key));
    let value = kept.cloned().or(configured);
    let secret = match (&setting.kind, extension) {
        (SettingKind::Secret, Some(ext)) => Some(ext.secret_state(&setting.key)),
        _ => None,
    };
    RowInit {
        setting: setting.clone(),
        value: value
            .or_else(|| setting.default_value.clone())
            .unwrap_or_default(),
        secret,
    }
}

fn field_value(config: &[Field], key: &str) -> Option<String> {
    let field = config.iter().find(|field| field.name == key);
    field.map(|field| field.value.clone())
}
