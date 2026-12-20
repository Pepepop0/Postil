//! The base controls of the Core, themed from `theme`: switch, segmented control, dropdown,
//! single-line text field, tooltip, dialog and scrollbar.

mod choice;
mod dialog;
mod dropdown;
mod menu_index;
mod scrollbar;
mod segmented;
mod switch;
mod text_field;
mod tooltip;

use gpui::App;

pub use choice::Choice;
pub use dialog::{Dialog, DialogClosed};
pub use dropdown::{Dropdown, DropdownEvent};
pub use menu_index::{Step, step, step_for_key};
pub use scrollbar::{Scrollbar, Thumb, offset_for_thumb, scrollbar, thumb_for};
pub use segmented::{Segmented, SegmentedEvent};
pub use switch::{Switch, SwitchEvent};
pub use text_field::{TEXT_FIELD_CONTEXT, TextField, TextFieldEvent};
pub use tooltip::{TOOLTIP_DELAY, Tooltip, TooltipExt, key_cap};

/// Registers the key bindings the widgets need; call once at startup.
pub fn bind_keys(cx: &mut App) {
    text_field::bind_keys(cx);
}
