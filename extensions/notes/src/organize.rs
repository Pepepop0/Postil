//! Deleting, moving and grouping notes, with the toasts (and undo) they offer.

use postil_sdk::{Button, Drop as DropEvent, DropPosition, Notice};

use crate::app::{App, Form, View};
use crate::ids;
use crate::listing::Filter;
use crate::ops::{Deleted, EmptyNotes};
use crate::view_common::button;

const NEW_FOLDER: &str = "Nova pasta";

/// What the toast's undo button reverts.
#[derive(Debug)]
pub enum Undo {
    /// A note sent to the archive under this name.
    Delete { archived: String },
    /// A note moved out of `folder` (`None`: it had none).
    Move {
        file: String,
        folder: Option<String>,
    },
}

impl App {
    fn announce(&mut self, text: &str, action: Button) {
        self.notice = Some(Notice {
            text: text.to_owned(),
            action: Some(action),
        });
    }

    fn offer_undo(&mut self, text: &str, undo: Undo) {
        self.undo = Some(undo);
        self.announce(text, button(ids::UNDO, "Desfazer"));
    }

    pub(crate) fn undo(&mut self) -> Result<(), String> {
        let Some(undo) = self.undo.take() else {
            return Ok(());
        };
        match undo {
            Undo::Delete { archived } => self.store.restore(&archived).map(|_| ()),
            Undo::Move { file, folder } => self.store.set_folder(&file, folder.as_deref()),
        }
    }

    /// Deletes or archives a note and leaves the detail view when it was the open one.
    pub(crate) fn delete(&mut self, file: &str) -> Result<(), String> {
        let policy = if self.settings.delete_empty {
            EmptyNotes::Remove
        } else {
            EmptyNotes::Archive
        };
        let deleted = self.store.delete_note(file, policy)?;
        if self.ui.selected.as_deref() == Some(file) {
            self.ui.selected = None;
        }
        if matches!(&self.view, View::Detail(open) if open.file == file) {
            self.view = View::List;
            self.store.set_last(None);
        }
        if let Deleted::Archived(archived) = deleted {
            self.offer_undo("Nota movida para o arquivo", Undo::Delete { archived });
        }
        Ok(())
    }

    /// Moves a note to a folder (`None`: no folder) and offers to move it back.
    pub(crate) fn move_note(&mut self, file: &str, folder: Option<&str>) -> Result<(), String> {
        let previous = self
            .store
            .notes
            .get(file)
            .and_then(|rec| rec.meta.folder.clone());
        self.store.set_folder(file, folder)?;
        if previous.as_deref() == folder {
            return Ok(());
        }
        let target = match folder {
            Some(id) => format!("“{}”", self.store.folder(id)?.name),
            None => "Sem pasta".to_owned(),
        };
        let undo = Undo::Move {
            file: file.to_owned(),
            folder: previous,
        };
        self.offer_undo(&format!("Movida para {target}"), undo);
        Ok(())
    }

    /// Rows are always draggable. The middle of a row makes a folder; the edges reorder, which
    /// switches the list to manual order starting from the order on screen (so day groups end).
    pub(crate) fn on_dropped(&mut self, drop: &DropEvent) -> Result<(), String> {
        if !matches!(self.view, View::List) && !self.is_split() {
            return Ok(());
        }
        match drop.position {
            DropPosition::Onto if self.store.notes.contains_key(&drop.target) => {
                self.drop_on_note(&drop.item, &drop.target)
            }
            DropPosition::Onto => self.drop_on_chip(&drop.item, &drop.target),
            DropPosition::Before => self.store.reorder(&drop.item, &drop.target, false),
            DropPosition::After => self.store.reorder(&drop.item, &drop.target, true),
        }
    }

    fn drop_on_chip(&mut self, file: &str, chip: &str) -> Result<(), String> {
        match chip {
            ids::CHIP_ARCHIVE => self.delete(file),
            ids::CHIP_NONE => self.move_note(file, None),
            ids::CHIP_ALL => Ok(()),
            _ => match chip.strip_prefix(ids::CHIP_FOLDER_PREFIX) {
                Some(id) => self.move_note(file, Some(id)),
                None => Ok(()),
            },
        }
    }

    /// A note dropped on the middle of another one: a new folder holds both.
    fn drop_on_note(&mut self, file: &str, target: &str) -> Result<(), String> {
        let known = self.store.notes.contains_key(file);
        if file == target || !known {
            return Ok(());
        }
        let id = self.store.add_folder_unique(NEW_FOLDER);
        self.store.set_folder(file, Some(&id))?;
        self.store.set_folder(target, Some(&id))?;
        let open = button(&format!("{}{id}", ids::OPEN_FOLDER_PREFIX), "Abrir");
        self.announce("Pasta criada com as duas notas", open);
        Ok(())
    }

    /// Shows the list filtered to one folder, without leftover search or color.
    pub(crate) fn open_folder(&mut self, id: &str) -> Result<(), String> {
        self.store.folder(id)?;
        self.ui.filter = Filter::Folder(id.to_owned());
        self.ui.color = None;
        self.ui.query.clear();
        self.ui.form = Form::Closed;
        Ok(())
    }
}
