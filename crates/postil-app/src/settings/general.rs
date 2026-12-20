//! Settings › Geral: interface density, the organize switch and notifications.

use gpui::{
    AnyElement, AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled,
    WeakEntity, Window, div, px,
};

use super::page::{RowText, note, row, section, title};
use super::search::matches;
use crate::app::Hub;
use crate::theme::Density;
use crate::widgets::{Choice, Segmented, SegmentedEvent, Switch, SwitchEvent};

const COMFORTABLE: &str = "confortavel";
const COMPACT: &str = "compacta";

/// The values the controls start with; the hub is busy opening the dialog, so it hands them over.
#[derive(Debug, Clone, Copy)]
pub struct GeneralInit {
    pub density: Density,
    pub organize: bool,
    pub notifications: bool,
}

pub struct GeneralPage {
    hub: WeakEntity<Hub>,
    density: Entity<Segmented>,
    organize: Entity<Switch>,
    notifications: Entity<Switch>,
    query: String,
}

fn density_value(density: Density) -> &'static str {
    match density {
        Density::Comfortable => COMFORTABLE,
        Density::Compact => COMPACT,
    }
}

impl GeneralPage {
    pub fn new(hub: Entity<Hub>, init: GeneralInit, cx: &mut Context<Self>) -> Self {
        let options = vec![
            Choice::new(COMFORTABLE, "Confortável"),
            Choice::new(COMPACT, "Compacta"),
        ];
        let density = cx.new(|_| Segmented::new(options, Some(density_value(init.density))));
        let organize = cx.new(|cx| Switch::new(init.organize, cx));
        let notifications = cx.new(|cx| Switch::new(init.notifications, cx));
        cx.subscribe(&density, |page, _, event: &SegmentedEvent, cx| {
            let SegmentedEvent::Selected(value) = event;
            let density = match value.as_ref() {
                COMPACT => Density::Compact,
                _ => Density::Comfortable,
            };
            page.with_hub(cx, |hub, cx| hub.set_density(density, cx));
        })
        .detach();
        cx.subscribe(&organize, |page, _, event: &SwitchEvent, cx| {
            let SwitchEvent::Toggled(on) = *event;
            page.with_hub(cx, |hub, cx| hub.set_organize_mode(on, cx));
        })
        .detach();
        cx.subscribe(&notifications, |page, _, event: &SwitchEvent, cx| {
            let SwitchEvent::Toggled(on) = *event;
            page.with_hub(cx, |hub, cx| hub.set_notifications(on, cx));
        })
        .detach();
        // Organize mode also changes from elsewhere (the palette): keep the switch honest.
        cx.observe(&hub, |page, hub, cx| page.follow(&hub, cx))
            .detach();
        Self {
            hub: hub.downgrade(),
            density,
            organize,
            notifications,
            query: String::new(),
        }
    }

    pub fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        self.query = query.to_owned();
        cx.notify();
    }

    pub fn density_control(&self) -> &Entity<Segmented> {
        &self.density
    }

    pub fn organize_control(&self) -> &Entity<Switch> {
        &self.organize
    }

    fn with_hub(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut Hub, &mut Context<Hub>)) {
        if let Some(hub) = self.hub.upgrade() {
            hub.update(cx, change);
        }
    }

    fn follow(&mut self, hub: &Entity<Hub>, cx: &mut Context<Self>) {
        let (density, organize, notifications) = {
            let hub = hub.read(cx);
            (
                density_value(hub.density),
                hub.organize_mode(),
                hub.notifications_enabled(),
            )
        };
        self.density.update(cx, |d, cx| d.set_selected(density, cx));
        self.organize.update(cx, |s, cx| s.set_on(organize, cx));
        self.notifications
            .update(cx, |s, cx| s.set_on(notifications, cx));
    }

    fn warnings(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(hub) = self.hub.upgrade() else {
            return Vec::new();
        };
        let warnings = &hub.read(cx).registry.warnings;
        let warn = crate::theme::warn();
        warnings
            .iter()
            .map(|text| note(text.clone(), warn).into_any_element())
            .collect()
    }
}

impl Render for GeneralPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let blocks = [
            (
                "Interface",
                RowText::new("Densidade", "Altura das linhas de lista nos cards"),
                self.density.clone().into_any_element(),
            ),
            (
                "Canvas",
                RowText::new(
                    "Organizar canvas",
                    "Arraste e redimensione os cards na grade",
                ),
                self.organize.clone().into_any_element(),
            ),
            (
                "Notificações",
                RowText::new("Notificações", "Avisos do sistema enviados pelas extensões"),
                self.notifications.clone().into_any_element(),
            ),
        ];
        let sections = blocks
            .into_iter()
            .filter(|(_, text, _)| matches(&self.query, &[&text.label, &text.description]))
            .map(|(label, text, control)| {
                section(label, vec![row(text, control).into_any_element()])
            });
        div()
            .pb(px(crate::theme::SPACE_24))
            .child(title("Geral", None))
            .children(self.warnings(cx))
            .children(sections)
    }
}
