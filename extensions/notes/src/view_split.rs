//! The expanded card with a note open: the list on the left, the note on the right.

use postil_sdk::Card;

use crate::app::{App, Open};
use crate::ids;
use crate::view_common::shortcut;
use crate::{view_detail, view_list};

pub fn card(app: &App, open: &Open) -> Card {
    let list = view_list::card(app);
    let mut buttons = list.buttons;
    buttons.extend(view_detail::toolbar(app, open));
    let mut shortcuts = view_detail::shortcuts();
    shortcuts.push(shortcut("ctrl+n", ids::NEW));
    shortcuts.push(shortcut("ctrl+f", ids::FOCUS_SEARCH));
    Card {
        buttons,
        shortcuts,
        detail: view_detail::editor(app, open),
        ..list
    }
}
