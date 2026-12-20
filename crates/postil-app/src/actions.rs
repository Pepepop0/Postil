//! App-level gpui actions that more than one place dispatches or handles.

gpui::actions!(
    postil,
    [
        /// Opens the command palette.
        OpenPalette,
        /// Opens the settings dialog.
        OpenSettings,
    ]
);
