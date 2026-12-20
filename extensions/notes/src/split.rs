//! Events that depend on the card size: the side panel and the list beside the open note.

use postil_sdk::Field;

use crate::app::{App, View};
use crate::ids;

/// Actions that belong to the open note; the rest belong to the list.
pub fn is_detail_action(id: &str) -> bool {
    matches!(
        id,
        ids::BACK | ids::PREVIOUS | ids::NEXT | ids::TOGGLE_EDIT | ids::DELETE | ids::PIN
    ) || id.starts_with(ids::COLOR_PREFIX)
}

impl App {
    /// An expanded card with a note open shows the list and the note together.
    pub(crate) fn is_split(&self) -> bool {
        self.expanded && matches!(self.view, View::Detail(_))
    }

    /// Applies a confirmed settings change in place. Moving the notes folder starts over.
    pub(crate) fn on_settings_changed(&mut self, fields: &[Field]) -> Result<(), String> {
        let next = self.settings.reconfigured(fields);
        let moved = next.notes_dir != self.settings.notes_dir;
        self.settings = next;
        if moved {
            self.reset_session();
            return Ok(());
        }
        self.store
            .clean_archive(self.settings.archive_cleanup_days, self.local())
    }

    pub(crate) fn on_node_clicked(&mut self, id: &str) -> Result<(), String> {
        if !self.expanded {
            return Ok(());
        }
        if matches!(self.view, View::Archive(_)) {
            self.view = View::List;
        }
        self.select_chip(id);
        Ok(())
    }
}
