//! The expanded card: the list (or timesheet) on the left, the open issue on the right.

use postil_sdk::{Card, Component};

use crate::view_common::REFRESH;

/// Marks the rows of `key` as selected; timesheet rows are `KEY#worklog`.
fn select_issue(body: &mut [Component], key: &str) {
    for component in body {
        let Component::Items(spec) = component else {
            continue;
        };
        for item in &mut spec.items {
            item.selected = item.id.split('#').next() == Some(key);
        }
    }
}

/// `origin` keeps the body; `issue` supplies the detail column, its buttons and shortcuts.
/// The origin's refresh button is dropped because a refresh reloads the open issue.
pub fn two_columns(origin: Card, issue: Card, key: &str) -> Card {
    let mut body = origin.body;
    select_issue(&mut body, key);
    let mut buttons = issue.buttons;
    buttons.extend(origin.buttons.into_iter().filter(|b| b.id != REFRESH));
    Card {
        body,
        detail: issue.body,
        buttons,
        shortcuts: issue.shortcuts,
        ..origin
    }
}
