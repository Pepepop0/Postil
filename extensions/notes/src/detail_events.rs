//! Event handling for the note detail view and the archive view.

use crate::app::{App, Open, View};
use crate::ids;
use crate::names::stem;

impl App {
    fn open_note(&mut self) -> Option<&mut Open> {
        match &mut self.view {
            View::Detail(open) => Some(open),
            _ => None,
        }
    }

    /// Shows the note, reading its text fresh from disk.
    pub(crate) fn open(&mut self, file: &str) -> Result<(), String> {
        let text = self.store.reload(file)?;
        self.view = View::Detail(Open {
            file: file.to_owned(),
            text,
            editing: !self.settings.open_formatted,
            title_draft: stem(file).to_owned(),
            dirty: false,
            fresh: false,
        });
        self.ui.selected = Some(file.to_owned());
        self.ui.form = crate::app::Form::Closed;
        Ok(())
    }

    /// Asks the title input for focus in the next card only.
    pub(crate) fn mark_fresh(&mut self) {
        if let Some(open) = self.open_note() {
            open.fresh = true;
        }
    }

    /// Writes the open note's text again when its last write failed.
    fn flush(&mut self) -> Result<(), String> {
        let store = &mut self.store;
        let Some(open) = (match &mut self.view {
            View::Detail(open) => Some(open),
            _ => None,
        }) else {
            return Ok(());
        };
        if open.dirty {
            store.save_text(&open.file, &open.text)?;
            open.dirty = false;
        }
        Ok(())
    }

    pub(crate) fn on_text(&mut self, text: &str) -> Result<(), String> {
        let store = &mut self.store;
        let View::Detail(open) = &mut self.view else {
            return Ok(());
        };
        open.text = text.to_owned();
        open.dirty = true;
        store.save_text(&open.file, text)?;
        open.dirty = false;
        Ok(())
    }

    pub(crate) fn detail_action(&mut self, id: &str) -> Result<(), String> {
        let Some(open) = self.open_note() else {
            return Ok(());
        };
        let file = open.file.clone();
        match id {
            ids::BACK | ids::ESCAPE => self.close(),
            ids::PIN => self.toggle_pin(&file),
            ids::DELETE => self.delete(&file),
            ids::PREVIOUS => self.step(-1),
            ids::NEXT => self.step(1),
            ids::TOGGLE_EDIT => {
                open.editing = !open.editing;
                Ok(())
            }
            choice => self.toggle_color(&file, choice),
        }
    }

    /// Picking the active color again clears it.
    fn toggle_color(&mut self, file: &str, choice: &str) -> Result<(), String> {
        let Some(color) = choice.strip_prefix(ids::COLOR_PREFIX) else {
            return Ok(());
        };
        let current = self
            .store
            .notes
            .get(file)
            .and_then(|rec| rec.meta.color.as_deref());
        let value = if current == Some(color) {
            ids::NONE
        } else {
            color
        };
        self.apply_choice(file, &format!("{}{value}", ids::COLOR_PREFIX))
    }

    fn close(&mut self) -> Result<(), String> {
        self.flush()?;
        self.view = View::List;
        Ok(())
    }

    /// Opens the previous or next note of the current list.
    fn step(&mut self, delta: isize) -> Result<(), String> {
        self.flush()?;
        let Some(open) = self.open_note() else {
            return Ok(());
        };
        let current = open.file.clone();
        let files = self.visible_files();
        let Some(index) = files.iter().position(|file| *file == current) else {
            return Ok(());
        };
        let Some(target) = index.checked_add_signed(delta).and_then(|i| files.get(i)) else {
            return Ok(());
        };
        self.open(target)
    }

    pub(crate) fn detail_input_changed(&mut self, name: &str, value: &str) -> Result<(), String> {
        if name != ids::INPUT_TITLE {
            return Ok(());
        }
        if let Some(open) = self.open_note() {
            open.title_draft = value.to_owned();
        }
        self.rename_open(value).map(|_| ())
    }

    pub(crate) fn detail_input_submitted(&mut self, name: &str, value: &str) -> Result<(), String> {
        if name != ids::INPUT_TITLE {
            return Ok(());
        }
        let file = self.rename_open(value)?;
        if let Some(open) = self.open_note() {
            open.title_draft = stem(&file).to_owned();
        }
        Ok(())
    }

    /// Flushes pending text, then renames the open note after `title`.
    fn rename_open(&mut self, title: &str) -> Result<String, String> {
        self.flush()?;
        let store = &mut self.store;
        let View::Detail(open) = &mut self.view else {
            return Err("Nenhuma nota aberta".to_owned());
        };
        let renamed = store.rename_note(&open.file, title)?;
        open.file.clone_from(&renamed);
        self.ui.selected = Some(renamed.clone());
        Ok(renamed)
    }

    pub(crate) fn archive_action(&mut self, id: &str) -> Result<(), String> {
        let selected = match &self.view {
            View::Archive(selected) => selected.clone(),
            _ => None,
        };
        match (id, selected) {
            (ids::BACK | ids::ESCAPE, _) => {
                self.view = View::List;
                Ok(())
            }
            (ids::EMPTY_ARCHIVE, _) => {
                self.view = View::Archive(None);
                self.store.empty_archive()
            }
            (ids::RESTORE | ids::DELETE_FOREVER, Some(file)) => self.archive_menu(&file, id),
            _ => Ok(()),
        }
    }

    pub(crate) fn archive_menu(&mut self, file: &str, value: &str) -> Result<(), String> {
        let result = match value {
            ids::RESTORE => self.store.restore(file).map(|_| ()),
            ids::DELETE_FOREVER => self.store.delete_forever(file),
            _ => return Ok(()),
        };
        if matches!(&self.view, View::Archive(Some(selected)) if selected == file) {
            self.view = View::Archive(None);
        }
        result
    }
}
