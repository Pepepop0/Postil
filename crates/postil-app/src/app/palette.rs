//! The command palette as the hub drives it: the entries it lists and what running one does.

use gpui::{AppContext, Context, Entity, Window};

use super::hub::Hub;
use crate::palette::{PaletteCommand, PaletteEvent, PaletteItem, PaletteView};
use crate::widgets::{Dialog, DialogClosed};

const DIALOG_SIZE: (f32, f32) = (680.0, 480.0);
const CARD_DETAIL: &str = "card";

/// The dialog and the content it shows.
pub struct OpenPaletteDialog {
    dialog: Entity<Dialog>,
    view: Entity<PaletteView>,
}

impl Hub {
    /// Opens the palette over the canvas; not while it or another modal is open.
    pub fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.is_some() || self.settings_open() {
            return;
        }
        let items = self.palette_items();
        let view = cx.new(|cx| PaletteView::new(items, window, cx));
        let dialog = cx.new(|cx| Dialog::new(view.clone(), DIALOG_SIZE, window, cx));
        view.update(cx, |view, cx| view.focus_field(window, cx));
        cx.subscribe(&dialog, |hub, _, _: &DialogClosed, cx| {
            hub.palette = None;
            cx.notify();
        })
        .detach();
        let closing = dialog.downgrade();
        cx.subscribe_in(
            &view,
            window,
            move |_, _, event: &PaletteEvent, window, cx| {
                // An Err means the dialog is already gone.
                let _ = closing.update(cx, |dialog, cx| dialog.close(window, cx));
                let PaletteEvent::Run(command) = event else {
                    return;
                };
                let command = command.clone();
                // After the dialog gives the focus back, so a command that moves it wins.
                cx.defer_in(window, move |hub, window, cx| {
                    hub.run_palette(command, window, cx)
                });
            },
        )
        .detach();
        self.palette = Some(OpenPaletteDialog { dialog, view });
        cx.notify();
    }

    pub fn palette_open(&self) -> bool {
        self.palette.is_some()
    }

    /// The content of the open palette.
    pub fn palette_view(&self) -> Option<Entity<PaletteView>> {
        self.palette.as_ref().map(|open| open.view.clone())
    }

    pub(super) fn palette_dialog(&self) -> Option<Entity<Dialog>> {
        self.palette.as_ref().map(|open| open.dialog.clone())
    }

    /// The fixed actions, one switch per installed extension and one jump per visible card.
    fn palette_items(&self) -> Vec<PaletteItem> {
        let organize = self.organize_mode();
        let organize_label = match organize {
            true => "Desligar organizar canvas",
            false => "Ligar organizar canvas",
        };
        let mut items = vec![
            action("Abrir Configurações", PaletteCommand::OpenSettings),
            action(organize_label, PaletteCommand::SetOrganize(!organize)),
        ];
        items.extend(self.extension_items());
        items.extend(self.cards.iter().map(|card| PaletteItem {
            label: format!("Ir para {}", card.display_title()),
            detail: Some(CARD_DETAIL.to_owned()),
            command: PaletteCommand::GoToCard(card.id.clone()),
        }));
        items
    }

    fn extension_items(&self) -> impl Iterator<Item = PaletteItem> + '_ {
        let installed = self.registry.entries.iter();
        installed
            .filter(|entry| entry.manifest.is_ok())
            .map(|entry| {
                let active = self.registry.is_active(&entry.id);
                let verb = if active { "Desativar" } else { "Ativar" };
                let command = PaletteCommand::SetExtension {
                    id: entry.id.clone(),
                    active: !active,
                };
                action(&format!("{verb} {}", entry.title()), command)
            })
    }

    fn run_palette(
        &mut self,
        command: PaletteCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            PaletteCommand::OpenSettings => self.open_settings(window, cx),
            PaletteCommand::SetOrganize(on) => self.set_organize_mode(on, cx),
            PaletteCommand::SetExtension { id, active } => {
                self.set_extension_active(&id, active, cx)
            }
            PaletteCommand::GoToCard(id) => self.go_to_card(&id, window, cx),
        }
    }

    /// Expands the card and gives it the keyboard focus.
    fn go_to_card(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.set_organize_mode(false, cx);
        self.expand_card(id, cx);
        let focus = self.cards.iter().find(|c| c.id == id);
        if let Some(focus) = focus.and_then(|card| card.focus.as_ref()) {
            window.focus(focus, cx);
        }
    }
}

fn action(label: &str, command: PaletteCommand) -> PaletteItem {
    PaletteItem {
        label: label.to_owned(),
        detail: None,
        command,
    }
}
