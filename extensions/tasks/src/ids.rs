//! Action, menu and input ids shared by the cards and the event handlers.

// List actions.
pub const FOCUS_CAPTURE: &str = "focus-capture";
pub const SELECT_UP: &str = "select-up";
pub const SELECT_DOWN: &str = "select-down";
pub const OPEN_SELECTED: &str = "open-selected";
pub const COMPLETE_SELECTED: &str = "complete-selected";
pub const DELETE_SELECTED: &str = "delete-selected";
pub const ESCAPE: &str = "escape";
pub const VIEW_PREFIX: &str = "view:";

// Detail actions.
pub const BACK: &str = "back";
pub const PREVIOUS: &str = "previous";
pub const NEXT: &str = "next";
pub const TOGGLE_EDIT: &str = "toggle-edit";
pub const REMINDER_REMOVE_PREFIX: &str = "reminder-remove:";

// Actions on one task, from its row menu or its detail card.
pub const COMPLETE: &str = "complete";
pub const DELETE: &str = "delete";
pub const EVENT: &str = "event";
pub const DATE_PREFIX: &str = "date:";
pub const PRIORITY_PREFIX: &str = "priority:";
pub const COLOR_PREFIX: &str = "color:";
pub const REPEAT_PREFIX: &str = "repeat:";
pub const NONE: &str = "none";

// Date shortcuts after `DATE_PREFIX`.
pub const TODAY: &str = "today";
pub const TOMORROW: &str = "tomorrow";
pub const WEEKEND: &str = "weekend";
pub const NEXT_WEEK: &str = "nextweek";

pub const UNDO: &str = "undo";

pub const INPUT_CAPTURE: &str = "capture";
pub const INPUT_TITLE: &str = "title";
pub const INPUT_DATE: &str = "date";
pub const INPUT_TIME: &str = "time";
pub const INPUT_REMINDERS: &str = "reminders";
