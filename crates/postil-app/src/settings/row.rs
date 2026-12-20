//! One setting of an extension page: label and description on the left, the control on the
//! right, and what went wrong under it. Text commits on Enter or blur, everything else at once.

mod control;
mod view;

use gpui::{Context, Entity, EventEmitter, Focusable, Window};
use postil_host::{SecretState, Setting, SettingKind};

use crate::widgets::{DropdownEvent, SegmentedEvent, SwitchEvent, TextField, TextFieldEvent};

pub use control::{Control, MultiControl, SecretControl};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowEvent {
    /// The user confirmed `value` for the setting `key`; the owner stores it and answers with
    /// [`SettingRow::finish`].
    Commit { key: String, value: String },
    /// The user pressed the action button.
    Action(String),
}

/// What a row starts from.
pub struct RowInit {
    pub setting: Setting,
    /// The value in `config.toml` (or the default).
    pub value: String,
    pub secret: Option<SecretState>,
}

pub struct SettingRow {
    setting: Setting,
    control: Control,
    /// The last value known to be stored; immediate controls go back to it on an error.
    committed: String,
    /// The value being stored; set between the commit event and `finish`.
    pending: Option<String>,
    error: Option<String>,
    result: Option<String>,
}

impl EventEmitter<RowEvent> for SettingRow {}

impl SettingRow {
    pub fn new(init: RowInit, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let RowInit {
            setting,
            value,
            secret,
        } = init;
        let control = control::build(&setting, &value, secret, window, cx);
        let row = Self {
            setting,
            control,
            committed: value,
            pending: None,
            error: None,
            result: None,
        };
        row.wire(cx);
        row
    }

    pub fn key(&self) -> &str {
        &self.setting.key
    }

    pub fn setting(&self) -> &Setting {
        &self.setting
    }

    pub fn control(&self) -> &Control {
        &self.control
    }

    /// The last value known to be stored.
    pub fn committed(&self) -> &str {
        &self.committed
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The answer of an action, shown under the row.
    pub fn result(&self) -> Option<&str> {
        self.result.as_deref()
    }

    pub fn set_result(&mut self, result: Option<&str>, cx: &mut Context<Self>) {
        if self.result.as_deref() == result {
            return;
        }
        self.result = result.map(str::to_owned);
        cx.notify();
    }

    /// A secret whose keyring cannot be reached: nothing can be typed.
    pub fn is_disabled(&self) -> bool {
        matches!(&self.control, Control::Secret(s) if matches!(s.state, SecretState::Unavailable(_)))
    }

    /// The owner stored (or refused) the value of the last `Commit`. `secret` is the new state
    /// of a secret setting.
    pub fn finish(
        &mut self,
        result: Result<(), String>,
        secret: Option<SecretState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(value) = self.pending.take() else {
            return;
        };
        match result {
            Ok(()) => {
                self.error = None;
                self.committed = value;
                self.stored(secret, window, cx);
            }
            Err(message) => {
                self.error = Some(message);
                self.revert(cx);
            }
        }
        cx.notify();
    }

    fn stored(&mut self, secret: Option<SecretState>, window: &mut Window, cx: &mut Context<Self>) {
        match &mut self.control {
            Control::Secret(control) => {
                control.state = secret.unwrap_or(SecretState::Missing);
                control.editing = false;
                control.field.update(cx, |field, cx| field.set_text("", cx));
            }
            Control::Multi(control) => {
                control.selected = control::split_list(&self.committed);
                control.picker = control::picker(&control.options, &control.selected, window, cx);
                self.wire_picker(cx);
            }
            _ => {}
        }
    }

    /// Puts an immediate control back to the stored value. Text keeps what the user typed.
    fn revert(&mut self, cx: &mut Context<Self>) {
        let committed = self.committed.clone();
        match &self.control {
            Control::Toggle(switch) => {
                switch.update(cx, |s, cx| s.set_on(committed == "true", cx));
            }
            Control::Select(dropdown) => {
                dropdown.update(cx, |d, cx| d.set_selected(&committed, cx));
            }
            Control::Segmented(segmented) => {
                segmented.update(cx, |s, cx| s.set_selected(&committed, cx));
            }
            _ => {}
        }
    }

    fn submit(&mut self, value: String, cx: &mut Context<Self>) {
        if self.pending.is_some() || self.is_disabled() {
            return;
        }
        self.pending = Some(value.clone());
        let key = self.setting.key.clone();
        cx.emit(RowEvent::Commit { key, value });
    }

    /// What the action button does.
    pub fn press(&mut self, cx: &mut Context<Self>) {
        if let SettingKind::Action(action) = &self.setting.kind {
            self.result = None;
            cx.emit(RowEvent::Action(action.id.clone()));
            cx.notify();
        }
    }

    /// What `Substituir` does: shows the field for a new secret.
    pub fn begin_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Control::Secret(control) = &mut self.control else {
            return;
        };
        control.editing = true;
        window.focus(&control.field.read(cx).focus_handle(cx), cx);
        cx.notify();
    }

    /// What `Limpar` does: removes the secret from the keyring.
    pub fn clear_secret(&mut self, cx: &mut Context<Self>) {
        self.submit(String::new(), cx);
    }

    fn wire(&self, cx: &mut Context<Self>) {
        match &self.control {
            Control::Text(field) => self.wire_text(field, cx),
            Control::Secret(control) => self.wire_secret(&control.field, cx),
            Control::Toggle(switch) => {
                cx.subscribe(switch, |row, _, event: &SwitchEvent, cx| {
                    let SwitchEvent::Toggled(on) = *event;
                    row.submit(on.to_string(), cx);
                })
                .detach();
            }
            Control::Select(dropdown) => {
                cx.subscribe(dropdown, |row, _, event: &DropdownEvent, cx| {
                    let DropdownEvent::Selected(value) = event;
                    row.submit(value.to_string(), cx);
                })
                .detach();
            }
            Control::Segmented(segmented) => {
                cx.subscribe(segmented, |row, _, event: &SegmentedEvent, cx| {
                    let SegmentedEvent::Selected(value) = event;
                    row.submit(value.to_string(), cx);
                })
                .detach();
            }
            Control::Multi(_) => self.wire_picker(cx),
            Control::Action => {}
        }
    }

    fn wire_text(&self, field: &Entity<TextField>, cx: &mut Context<Self>) {
        cx.subscribe(field, |row, _, event: &TextFieldEvent, cx| match event {
            TextFieldEvent::Submitted(text) | TextFieldEvent::Blurred(text) => {
                if *text != row.committed {
                    row.submit(text.clone(), cx);
                }
            }
            TextFieldEvent::Cancelled => {
                row.error = None;
                cx.notify();
            }
            TextFieldEvent::Changed(_) => {}
        })
        .detach();
    }

    fn wire_secret(&self, field: &Entity<TextField>, cx: &mut Context<Self>) {
        cx.subscribe(field, |row, _, event: &TextFieldEvent, cx| match event {
            TextFieldEvent::Submitted(text) | TextFieldEvent::Blurred(text) if !text.is_empty() => {
                row.submit(text.clone(), cx)
            }
            TextFieldEvent::Submitted(_)
            | TextFieldEvent::Blurred(_)
            | TextFieldEvent::Cancelled => row.stop_replacing(cx),
            TextFieldEvent::Changed(_) => {}
        })
        .detach();
    }

    fn stop_replacing(&mut self, cx: &mut Context<Self>) {
        let Control::Secret(control) = &mut self.control else {
            return;
        };
        control.editing = false;
        control.field.update(cx, |field, cx| field.set_text("", cx));
        self.error = None;
        cx.notify();
    }

    fn wire_picker(&self, cx: &mut Context<Self>) {
        let Control::Multi(control) = &self.control else {
            return;
        };
        cx.subscribe(&control.picker, |row, _, event: &DropdownEvent, cx| {
            let DropdownEvent::Selected(value) = event;
            row.toggle_option(value, cx);
        })
        .detach();
    }

    /// Adds or removes `value` from the selection, keeping the order of the options.
    fn toggle_option(&mut self, value: &str, cx: &mut Context<Self>) {
        let Control::Multi(control) = &self.control else {
            return;
        };
        let chosen = |option: &crate::widgets::Choice| {
            let picked = option.value == value;
            picked != control.selected.iter().any(|s| *s == option.value)
        };
        let next: Vec<&str> = (control.options.iter())
            .filter(|option| chosen(option))
            .map(|option| option.value.as_ref())
            .collect();
        self.submit(next.join(","), cx);
    }
}
