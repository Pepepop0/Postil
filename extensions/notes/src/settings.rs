//! Options read from the extension's `config.toml` (passed in the `init` event).

use std::collections::HashMap;

use postil_sdk::{ColorStyle, Field, config_value};

use crate::meta::PALETTE;

const MAX_CLEANUP_DAYS: u32 = 365;
pub const COLOR_NAME_PREFIX: &str = "color_name_";

#[derive(Debug)]
pub struct Settings {
    pub offset: i32,
    pub notes_dir: String,
    pub open_formatted: bool,
    /// Deleting a blank note removes it for good instead of archiving it.
    pub delete_empty: bool,
    /// Archived notes older than this many days are removed; 0 never removes.
    pub archive_cleanup_days: u32,
    pub color_style: ColorStyle,
    color_names: HashMap<String, String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            offset: 0,
            notes_dir: String::new(),
            open_formatted: false,
            delete_empty: true,
            archive_cleanup_days: 0,
            color_style: ColorStyle::Bar,
            color_names: HashMap::new(),
        }
    }
}

impl Settings {
    pub fn from_config(fields: &[Field]) -> Self {
        Self {
            offset: config_value(fields, "host.utc_offset_secs")
                .and_then(|value| value.parse().ok())
                .unwrap_or(0),
            notes_dir: config_value(fields, "notes_dir")
                .unwrap_or_default()
                .to_owned(),
            open_formatted: config_value(fields, "open_formatted") == Some("true"),
            delete_empty: config_value(fields, "delete_empty") != Some("false"),
            archive_cleanup_days: config_value(fields, "archive_cleanup_days")
                .and_then(|value| value.trim().parse::<u32>().ok())
                .map_or(0, |days| days.min(MAX_CLEANUP_DAYS)),
            color_style: color_style(config_value(fields, "color_style")),
            color_names: color_names(fields),
        }
    }

    /// The settings after a `settings-changed`; the UTC offset is kept when the config omits it.
    pub fn reconfigured(&self, fields: &[Field]) -> Self {
        let mut next = Self::from_config(fields);
        if config_value(fields, "host.utc_offset_secs").is_none() {
            next.offset = self.offset;
        }
        next
    }

    /// The name the user gave the color, when there is one.
    pub fn custom_color_name(&self, id: &str) -> Option<&str> {
        self.color_names.get(id).map(String::as_str)
    }

    /// The configured name, or the palette id.
    pub fn color_label<'a>(&'a self, id: &'a str) -> &'a str {
        self.custom_color_name(id).unwrap_or(id)
    }
}

fn color_style(value: Option<&str>) -> ColorStyle {
    match value.map(str::trim) {
        Some("both") => ColorStyle::Both,
        Some("fill") => ColorStyle::Fill,
        _ => ColorStyle::Bar,
    }
}

fn color_names(fields: &[Field]) -> HashMap<String, String> {
    let named = fields.iter().filter_map(|field| {
        let id = field.name.strip_prefix(COLOR_NAME_PREFIX)?;
        let name = field.value.trim();
        (PALETTE.contains(&id) && !name.is_empty()).then(|| (id.to_owned(), name.to_owned()))
    });
    named.collect()
}
