//! One option of a dropdown or a segmented control.

use gpui::SharedString;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// What is stored and reported.
    pub value: SharedString,
    /// What is shown.
    pub label: SharedString,
}

impl Choice {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}
