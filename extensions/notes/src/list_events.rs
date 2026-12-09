//! Event handling for the list view: chips, folders, selection, menus, drag and drop.

use postil_sdk::{Drop as DropEvent, DropPosition};

use crate::app::{App, Form, View};
use crate::ids;
use crate::listing::Filter;

impl App {
    pub(crate) fn list_action(&mut self, id: &str) -> Result<(), String> {
        match id {
            ids::NEW => self.new_note(),
            ids::SORT => {
                self.store.cycle_sort();
                Ok(())
            }
            ids::GROUP => {
                self.store.toggle_grouping();
                Ok(())
            }
            ids::SELECT_UP => {
                self.move_selection(-1);
                Ok(())
            }
            ids::SELECT_DOWN => {
                self.move_selection(1);
                Ok(())
            }
            ids::OPEN_SELECTED => self.on_selected(|app, file| app.open(file)),
            ids::DELETE_SELECTED => self.on_selected(|app, file| app.delete(file)),
            ids::PIN_SELECTED => self.on_selected(|app, file| app.toggle_pin(file)),
            ids::ESCAPE => {
                self.escape();
                Ok(())
            }
            ids::FOLDER_NEW => {
                self.ui.form = Form::NewFolder(String::new());
                Ok(())
            }
            ids::FOLDER_RENAME => self.start_folder_rename(),
            ids::FOLDER_DELETE => self.delete_current_folder(),
            ids::CHIP_ARCHIVE => {
                self.view = View::Archive(None);
                Ok(())
            }
            chip => {
                self.select_chip(chip);
                Ok(())
            }
        }
    }

    fn select_chip(&mut self, chip: &str) {
        let filter = match chip {
            ids::CHIP_ALL => Filter::All,
            ids::CHIP_NONE => Filter::NoFolder,
            _ => match chip.strip_prefix(ids::CHIP_FOLDER_PREFIX) {
                Some(id) => Filter::Folder(id.to_owned()),
                None => return,
            },
        };
        self.ui.filter = filter;
        self.ui.form = Form::Closed;
    }

    fn escape(&mut self) {
        if !matches!(self.ui.form, Form::Closed) {
            self.ui.form = Form::Closed;
            return;
        }
        self.ui.query.clear();
    }

    fn new_note(&mut self) -> Result<(), String> {
        let folder = match &self.ui.filter {
            Filter::Folder(id) => Some(id.clone()),
            _ => None,
        };
        let file = self.store.create_note(folder.as_deref())?;
        self.open(&file)?;
        self.mark_fresh();
        Ok(())
    }

    fn on_selected(
        &mut self,
        action: fn(&mut App, &str) -> Result<(), String>,
    ) -> Result<(), String> {
        let Some(file) = self.ui.selected.clone() else {
            return Ok(());
        };
        action(self, &file)
    }

    /// File names in display order for the current scope and search.
    pub(crate) fn visible_files(&self) -> Vec<String> {
        self.store
            .visible(&self.ui.filter, &self.ui.query)
            .into_iter()
            .map(|rec| rec.file.clone())
            .collect()
    }

    fn move_selection(&mut self, delta: isize) {
        let files = self.visible_files();
        let Some(last) = files.len().checked_sub(1) else {
            return;
        };
        let current = self
            .ui
            .selected
            .as_ref()
            .and_then(|file| files.iter().position(|name| name == file));
        let next = match current {
            Some(index) => index.saturating_add_signed(delta).min(last),
            None if delta > 0 => 0,
            None => last,
        };
        self.ui.selected = Some(files[next].clone());
    }

    pub(crate) fn toggle_pin(&mut self, file: &str) -> Result<(), String> {
        let pinned = self
            .store
            .notes
            .get(file)
            .is_some_and(|rec| rec.meta.pinned);
        self.store.set_pinned(file, !pinned)
    }

    /// Deletes or archives a note and leaves the detail view when it was the open one.
    pub(crate) fn delete(&mut self, file: &str) -> Result<(), String> {
        self.store.delete_note(file)?;
        if self.ui.selected.as_deref() == Some(file) {
            self.ui.selected = None;
        }
        if matches!(&self.view, View::Detail(open) if open.file == file) {
            self.view = View::List;
        }
        Ok(())
    }

    pub(crate) fn list_menu(&mut self, file: &str, value: &str) -> Result<(), String> {
        match value {
            ids::PIN => self.toggle_pin(file),
            ids::DELETE => self.delete(file),
            ids::RENAME => {
                let draft = crate::names::stem(file).to_owned();
                self.ui.form = Form::RenameNote {
                    file: file.to_owned(),
                    draft,
                };
                Ok(())
            }
            _ => self.apply_choice(file, value),
        }
    }

    /// `color:<id>` and `move:<folder id>` menu entries (also used by the detail view).
    pub(crate) fn apply_choice(&mut self, file: &str, value: &str) -> Result<(), String> {
        if let Some(color) = value.strip_prefix(ids::COLOR_PREFIX) {
            return self
                .store
                .set_color(file, Some(color).filter(|c| *c != ids::NONE));
        }
        if let Some(folder) = value.strip_prefix(ids::MOVE_PREFIX) {
            return self
                .store
                .set_folder(file, Some(folder).filter(|f| *f != ids::NONE));
        }
        Ok(())
    }

    pub(crate) fn on_dropped(&mut self, drop: &DropEvent) -> Result<(), String> {
        if !matches!(self.view, View::List) {
            return Ok(());
        }
        match drop.position {
            DropPosition::Onto => self.drop_on_chip(&drop.item, &drop.target),
            DropPosition::Before => self.store.reorder(&drop.item, &drop.target, false),
            DropPosition::After => self.store.reorder(&drop.item, &drop.target, true),
        }
    }

    fn drop_on_chip(&mut self, file: &str, chip: &str) -> Result<(), String> {
        match chip {
            ids::CHIP_ARCHIVE => self.delete(file),
            ids::CHIP_NONE => self.store.set_folder(file, None),
            ids::CHIP_ALL => Ok(()),
            _ => match chip.strip_prefix(ids::CHIP_FOLDER_PREFIX) {
                Some(id) => self.store.set_folder(file, Some(id)),
                None => Ok(()),
            },
        }
    }

    pub(crate) fn list_input_changed(&mut self, name: &str, value: String) -> Result<(), String> {
        match (name, &mut self.ui.form) {
            (ids::INPUT_SEARCH, _) => self.ui.query = value,
            (ids::INPUT_NEW_FOLDER, Form::NewFolder(draft)) => *draft = value,
            (ids::INPUT_RENAME_FOLDER, Form::RenameFolder { draft, .. }) => *draft = value,
            (ids::INPUT_RENAME_NOTE, Form::RenameNote { draft, .. }) => *draft = value,
            _ => {}
        }
        Ok(())
    }

    pub(crate) fn list_input_submitted(&mut self, name: &str, value: &str) -> Result<(), String> {
        let form = std::mem::take(&mut self.ui.form);
        match (name, form) {
            (ids::INPUT_NEW_FOLDER, Form::NewFolder(_)) => {
                self.create_folder(value);
                Ok(())
            }
            (ids::INPUT_RENAME_FOLDER, Form::RenameFolder { id, .. }) => {
                self.rename_folder(&id, value)
            }
            (ids::INPUT_RENAME_NOTE, Form::RenameNote { file, .. }) => {
                self.rename_listed_note(&file, value)
            }
            (ids::INPUT_SEARCH, form) => {
                self.ui.form = form;
                self.on_selected(|app, file| app.open(file))
            }
            (_, form) => {
                self.ui.form = form;
                Ok(())
            }
        }
    }

    fn create_folder(&mut self, name: &str) {
        if name.trim().is_empty() {
            return;
        }
        let id = self.store.add_folder(name);
        self.ui.filter = Filter::Folder(id);
    }

    fn rename_folder(&mut self, id: &str, name: &str) -> Result<(), String> {
        if name.trim().is_empty() {
            return Ok(());
        }
        self.store.rename_folder(id, name)
    }

    fn rename_listed_note(&mut self, file: &str, title: &str) -> Result<(), String> {
        let renamed = self.store.rename_note(file, title)?;
        if self.ui.selected.as_deref() == Some(file) {
            self.ui.selected = Some(renamed);
        }
        Ok(())
    }

    fn start_folder_rename(&mut self) -> Result<(), String> {
        let Filter::Folder(id) = &self.ui.filter else {
            return Ok(());
        };
        let draft = self.store.folder(id)?.name.clone();
        self.ui.form = Form::RenameFolder {
            id: id.clone(),
            draft,
        };
        Ok(())
    }

    fn delete_current_folder(&mut self) -> Result<(), String> {
        let Filter::Folder(id) = self.ui.filter.clone() else {
            return Ok(());
        };
        self.store.delete_folder(&id)?;
        self.ui.filter = Filter::All;
        Ok(())
    }
}
