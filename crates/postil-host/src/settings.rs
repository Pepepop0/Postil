//! Applying settings changes: secrets go to the keyring, everything else to `config.toml`.

use std::fs;
use std::path::Path;

use toml_edit::{DocumentMut, Item, Value};

use crate::bindings::{Setting, SettingKind, SettingsSpec};
use crate::runtime::Extension;

const CONFIG_FILE: &str = "config.toml";

/// Whether a secret setting has a value in the keyring.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecretState {
    Saved,
    Missing,
    /// The keyring cannot be reached; the field must be disabled. Holds the reason.
    Unavailable(String),
}

impl Extension {
    pub fn secret_state(&self, key: &str) -> SecretState {
        match self.ports().secrets.exists(&self.manifest.id, key) {
            Ok(true) => SecretState::Saved,
            Ok(false) => SecretState::Missing,
            Err(reason) => SecretState::Unavailable(reason),
        }
    }

    /// Validates `value` against the setting `key` of `spec` and stores it. Nothing is
    /// written when validation fails. The running extension learns about it through
    /// `Command::ConfigChanged` (not needed for secrets, which are read on every request).
    pub fn commit_setting(
        &self,
        spec: &SettingsSpec,
        key: &str,
        value: &str,
    ) -> Result<(), String> {
        let setting = find_setting(spec, key)?;
        validate(&setting.kind, value).map_err(|e| format!("'{key}': {e}"))?;
        if matches!(setting.kind, SettingKind::Secret) {
            return self.commit_secret(key, value);
        }
        write_config_value(self.dir(), key, value)
    }

    fn commit_secret(&self, key: &str, value: &str) -> Result<(), String> {
        let (secrets, id) = (&self.ports().secrets, &self.manifest.id);
        // A pasted token often carries a trailing newline or spaces that break authentication.
        let value = value.trim();
        if value.is_empty() {
            return secrets.delete(id, key);
        }
        secrets.set(id, key, value)
    }
}

fn find_setting<'a>(spec: &'a SettingsSpec, key: &str) -> Result<&'a Setting, String> {
    let setting = spec
        .sections
        .iter()
        .flat_map(|section| &section.settings)
        .find(|setting| setting.key == key)
        .ok_or_else(|| format!("unknown setting '{key}'"))?;
    if matches!(setting.kind, SettingKind::Action(_)) {
        return Err(format!("'{key}' is an action, not a value"));
    }
    Ok(setting)
}

fn validate(kind: &SettingKind, value: &str) -> Result<(), String> {
    match kind {
        SettingKind::Text(_) | SettingKind::Secret => Ok(()),
        SettingKind::Toggle if matches!(value, "true" | "false") => Ok(()),
        SettingKind::Toggle => Err("must be true or false".to_owned()),
        SettingKind::Select(choices) | SettingKind::Segmented(choices) => {
            let known = choices.iter().any(|choice| choice.value == value);
            known
                .then_some(())
                .ok_or_else(|| format!("'{value}' is not a choice"))
        }
        SettingKind::Multiselect(choices) => {
            let mut parts = value.split(',').filter(|_| !value.is_empty());
            match parts.find(|part| !choices.iter().any(|choice| choice.value == *part)) {
                Some(part) => Err(format!("'{part}' is not a choice")),
                None => Ok(()),
            }
        }
        SettingKind::Action(_) => Err("actions have no value".to_owned()),
    }
}

/// Sets a string key in `<dir>/config.toml`, keeping comments, order and unknown keys.
/// The file is replaced atomically and created when missing.
fn write_config_value(dir: &Path, key: &str, value: &str) -> Result<(), String> {
    let path = dir.join(CONFIG_FILE);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("cannot read {CONFIG_FILE}: {e}")),
    };
    let mut doc: DocumentMut = text
        .parse()
        .map_err(|e| format!("invalid {CONFIG_FILE}: {e}"))?;
    set_string(&mut doc, key, value);
    let temp = dir.join(format!("{CONFIG_FILE}.tmp"));
    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    fs::write(&temp, doc.to_string()).map_err(|e| format!("cannot write {CONFIG_FILE}: {e}"))?;
    fs::rename(&temp, &path).map_err(|e| format!("cannot replace {CONFIG_FILE}: {e}"))
}

/// Replaces the value in place so the comment on its line survives.
fn set_string(doc: &mut DocumentMut, key: &str, text: &str) {
    let mut new = Value::from(text);
    if let Some(Item::Value(old)) = doc.get_mut(key) {
        *new.decor_mut() = old.decor().clone();
        *old = new;
        return;
    }
    doc[key] = Item::Value(new);
}
