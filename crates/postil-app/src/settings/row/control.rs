//! The control of one setting row, built from the kind of setting.

use gpui::{AppContext, Context, Entity, Window};
use postil_host::{SecretState, Setting, SettingKind};

use super::SettingRow;
use crate::theme;
use crate::widgets::{Choice, Dropdown, Segmented, Switch, TextField};

const PICK_LABEL: &str = "Escolher";

pub struct SecretControl {
    /// Masked; empty until the user types a new value.
    pub field: Entity<TextField>,
    pub state: SecretState,
    /// A saved secret is being replaced: the field is shown instead of the dots.
    pub editing: bool,
}

pub struct MultiControl {
    pub options: Vec<Choice>,
    pub selected: Vec<String>,
    pub picker: Entity<Dropdown>,
}

pub enum Control {
    Text(Entity<TextField>),
    Secret(SecretControl),
    Toggle(Entity<Switch>),
    Select(Entity<Dropdown>),
    Segmented(Entity<Segmented>),
    Multi(MultiControl),
    Action,
}

pub fn choices(options: &[postil_host::Choice]) -> Vec<Choice> {
    let option = |o: &postil_host::Choice| Choice::new(o.value.clone(), o.label.clone());
    options.iter().map(option).collect()
}

/// The values of a comma separated list; an empty string is no values.
pub fn split_list(value: &str) -> Vec<String> {
    let parts = value.split(',').map(str::trim).filter(|p| !p.is_empty());
    parts.map(str::to_owned).collect()
}

pub fn build(
    setting: &Setting,
    value: &str,
    secret: Option<SecretState>,
    window: &mut Window,
    cx: &mut Context<SettingRow>,
) -> Control {
    match &setting.kind {
        SettingKind::Text(placeholder) => {
            let placeholder = placeholder.clone();
            Control::Text(cx.new(|cx| {
                TextField::new(value, window, cx)
                    .with_placeholder(placeholder)
                    .with_font(theme::CODE_FONT)
            }))
        }
        SettingKind::Secret => {
            let field = cx.new(|cx| TextField::new("", window, cx).secret());
            let state = secret.unwrap_or(SecretState::Missing);
            Control::Secret(SecretControl {
                field,
                state,
                editing: false,
            })
        }
        SettingKind::Toggle => Control::Toggle(cx.new(|cx| Switch::new(value == "true", cx))),
        SettingKind::Select(options) => {
            let options = choices(options);
            let selected = Some(value);
            Control::Select(cx.new(|cx| Dropdown::new(options, selected, window, cx)))
        }
        SettingKind::Segmented(options) => {
            let options = choices(options);
            Control::Segmented(cx.new(|_| Segmented::new(options, Some(value))))
        }
        SettingKind::Multiselect(options) => {
            let options = choices(options);
            let selected = split_list(value);
            let picker = picker(&options, &selected, window, cx);
            Control::Multi(MultiControl {
                options,
                selected,
                picker,
            })
        }
        SettingKind::Action(_) => Control::Action,
    }
}

/// The `Escolher` menu: the chosen options carry a check mark in their label.
pub fn picker(
    options: &[Choice],
    selected: &[String],
    window: &mut Window,
    cx: &mut Context<SettingRow>,
) -> Entity<Dropdown> {
    let marked: Vec<Choice> = (options.iter())
        .map(|option| match selected.iter().any(|s| *s == option.value) {
            true => Choice::new(
                option.value.clone(),
                format!("{}  {}", option.label, theme::CHECK_GLYPH),
            ),
            false => option.clone(),
        })
        .collect();
    cx.new(|cx| Dropdown::new(marked, None, window, cx).with_placeholder(PICK_LABEL))
}
