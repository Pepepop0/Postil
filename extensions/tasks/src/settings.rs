//! The `config.toml` keys and the UTC offset the host passes in `init`.

use postil_sdk::{Field, config_value};

const MAX_LEAD_MINUTES: u32 = 240;

#[derive(Debug, Clone)]
pub struct Settings {
    pub offset: i32,
    pub reminder_lead_minutes: u32,
    pub morning_summary: bool,
    pub completed_in_today: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            offset: 0,
            reminder_lead_minutes: 0,
            morning_summary: true,
            completed_in_today: true,
        }
    }
}

fn flag(fields: &[Field], key: &str) -> bool {
    config_value(fields, key) != Some("false")
}

impl Settings {
    pub fn from_fields(fields: &[Field]) -> Self {
        let lead = config_value(fields, "reminder_lead_minutes")
            .and_then(|value| value.trim().parse::<u32>().ok())
            .unwrap_or(0);
        Self {
            offset: config_value(fields, "host.utc_offset_secs")
                .and_then(|value| value.parse().ok())
                .unwrap_or(0),
            reminder_lead_minutes: lead.min(MAX_LEAD_MINUTES),
            morning_summary: flag(fields, "morning_summary"),
            completed_in_today: flag(fields, "completed_in_today"),
        }
    }
}
