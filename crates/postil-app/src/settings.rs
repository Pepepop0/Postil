//! The Settings dialog: navigation, the General and Extensions pages and one page per extension,
//! drawn from the settings spec the extension returns.

mod extension_page;
mod extensions;
mod general;
mod nav;
mod page;
mod row;
mod search;
mod status;
mod view;

use gpui::{App, KeyBinding};

use crate::actions::OpenSettings;

pub use extension_page::ExtensionPage;
pub use extensions::{ExtensionsEvent, ExtensionsPage};
pub use general::{GeneralInit, GeneralPage};
pub use nav::{NavGroup, NavItem, Page, nav_groups};
pub use row::{Control, MultiControl, RowEvent, RowInit, SecretControl, SettingRow};
pub use search::matches;
pub use status::{ExtRow, ExtStatus, StatusKind, extension_rows, status_of};
pub use view::{SettingsEvent, SettingsView};

/// Ctrl+, opens Settings from anywhere.
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("ctrl-,", OpenSettings, None)]);
}
