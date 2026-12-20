//! The user's `config.toml` as the host passes it to `init`.

use postil_sdk::{Field, config_value};

use crate::jql::{Filter, Sources};

const DEFAULT_MAX_RESULTS: u32 = 30;
const DEFAULT_DAILY_HOURS: f64 = 8.0;
const DEFAULT_ROUND_MINUTES: u64 = 5;
const ROUND_STEPS: [u64; 4] = [1, 5, 15, 30];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserFilter {
    pub name: String,
    pub jql: String,
}

#[derive(Debug, Default)]
pub struct Settings {
    pub base_url: Option<String>,
    /// The account email; only the settings status reads it, the host builds the auth header.
    pub email: Option<String>,
    pub open_jql: Option<String>,
    /// The filter the list opens with.
    pub default_filter: Filter,
    pub board: Option<u64>,
    pub daily_goal_secs: u64,
    pub max_results: u32,
    pub filters: Vec<UserFilter>,
    pub offset: i32,
    pub timer: bool,
    /// The timer's rounding step in minutes: one of 1, 5, 15, 30.
    pub round_minutes: u64,
    /// A config value that could not be understood; shown instead of the card.
    pub problem: Option<String>,
}

impl Settings {
    pub fn base(&self) -> Result<&str, String> {
        self.base_url
            .as_deref()
            .ok_or_else(|| "missing config key base_url".to_owned())
    }

    pub fn sources(&self) -> Sources<'_> {
        Sources {
            open_jql: self.open_jql.as_deref(),
            custom: &self.filters,
        }
    }

    /// Whether both settings produce the same list requests, so the shown list stays valid.
    pub fn same_list_source(&self, other: &Settings) -> bool {
        self.base_url == other.base_url
            && self.open_jql == other.open_jql
            && self.board == other.board
            && self.max_results == other.max_results
            && self.filters == other.filters
    }

    pub fn from_fields(fields: &[Field]) -> Self {
        let text = |key: &str| config_value(fields, key).map(str::trim);
        let filled = |key: &str| text(key).filter(|v| !v.is_empty()).map(str::to_owned);
        let mut settings = Settings {
            base_url: filled("base_url"),
            email: filled("email"),
            open_jql: filled("jql"),
            default_filter: text("default_filter")
                .and_then(Filter::from_slug)
                .unwrap_or_default(),
            max_results: max_results(text("max_results")),
            offset: text("host.utc_offset_secs")
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            daily_goal_secs: goal_secs(DEFAULT_DAILY_HOURS),
            timer: text("timer") != Some("false"),
            round_minutes: round_minutes(text("round_minutes")),
            ..Settings::default()
        };
        settings.problem = settings.read_complex(fields).err();
        settings
    }

    fn read_complex(&mut self, fields: &[Field]) -> Result<(), String> {
        let text = |key: &str| config_value(fields, key).map(str::trim);
        let filled = |key: &str| text(key).filter(|v| !v.is_empty());
        if let Some(raw) = filled("board") {
            self.board = Some(parse_board(raw)?);
        }
        if let Some(raw) = filled("daily_hours") {
            self.daily_goal_secs = parse_daily_hours(raw)?;
        }
        if let Some(raw) = text("filters") {
            self.filters = parse_filters(raw)?;
        }
        Ok(())
    }
}

fn max_results(raw: Option<&str>) -> u32 {
    let value = raw
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_MAX_RESULTS);
    value.clamp(5, 100)
}

fn round_minutes(raw: Option<&str>) -> u64 {
    raw.and_then(|v| v.parse().ok())
        .filter(|minutes| ROUND_STEPS.contains(minutes))
        .unwrap_or(DEFAULT_ROUND_MINUTES)
}

fn goal_secs(hours: f64) -> u64 {
    (hours * 3600.0).round() as u64
}

fn parse_daily_hours(raw: &str) -> Result<u64, String> {
    match raw.parse::<f64>() {
        Ok(hours) if hours.is_finite() && hours > 0.0 && hours <= 24.0 => Ok(goal_secs(hours)),
        _ => Err("config key daily_hours must be a number of hours between 0 and 24".to_owned()),
    }
}

fn digits_after(text: &str, marker: &str) -> Option<u64> {
    let tail = &text[text.find(marker)? + marker.len()..];
    let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// A board id, or any URL containing `boards/<id>` or `rapidView=<id>`.
fn parse_board(raw: &str) -> Result<u64, String> {
    let id = raw
        .parse()
        .ok()
        .or_else(|| digits_after(raw, "boards/"))
        .or_else(|| digits_after(raw, "rapidView="));
    id.ok_or_else(|| {
        "config key board must be a board id or a URL containing boards/<id> or rapidView=<id>"
            .to_owned()
    })
}

/// The host flattens the `[filters]` table to its inline TOML text.
fn parse_filters(raw: &str) -> Result<Vec<UserFilter>, String> {
    let invalid = |detail: String| format!("config table [filters] is invalid: {detail}");
    let wrapper: toml::Table = format!("filters = {raw}")
        .parse()
        .map_err(|error: toml::de::Error| invalid(error.message().to_owned()))?;
    let table = wrapper
        .get("filters")
        .and_then(toml::Value::as_table)
        .ok_or_else(|| invalid("expected a table".to_owned()))?;
    let mut filters = Vec::with_capacity(table.len());
    for (name, value) in table {
        let jql = value
            .as_str()
            .ok_or_else(|| invalid(format!("{name} must be a JQL string")))?;
        filters.push(UserFilter {
            name: name.clone(),
            jql: jql.to_owned(),
        });
    }
    filters.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(filters)
}
