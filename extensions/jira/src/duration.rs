//! The worklog duration typed by the user: `1h30`, `1h 30m`, `1.5h`, `1,5h`, `90m`, `90`,
//! `1:30`, `2d` (a day is 8 hours). Zero, invalid text and more than a day are rejected.

const HOUR: f64 = 3600.0;
const MINUTE: f64 = 60.0;
const WORK_DAY_HOURS: f64 = 8.0;
pub const MAX_SECS: u64 = 24 * 3600;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Unit {
    Hours,
    Minutes,
    Days,
}

struct Part {
    value: f64,
    unit: Option<Unit>,
    integer: bool,
}

/// The duration in seconds, or `None` when the text is not a positive duration up to 24 h.
pub fn parse_duration(text: &str) -> Option<u64> {
    let text: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| {
            if c == ',' {
                '.'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect();
    let secs = match text.split_once(':') {
        Some((hours, minutes)) => clock_secs(hours, minutes)?,
        None => parts_secs(&parts(&text)?)?,
    };
    (1..=MAX_SECS).contains(&secs).then_some(secs)
}

/// `h:mm` with whole numbers.
fn clock_secs(hours: &str, minutes: &str) -> Option<u64> {
    let digits = |text: &str| text.chars().all(|c| c.is_ascii_digit()) && !text.is_empty();
    if !digits(hours) || !digits(minutes) {
        return None;
    }
    let (hours, minutes): (u64, u64) = (hours.parse().ok()?, minutes.parse().ok()?);
    (minutes < 60).then(|| hours.saturating_mul(3600) + minutes * 60)
}

/// Splits `1h30m` into number/unit pairs; a unit-less number is only valid as the last part.
fn parts(text: &str) -> Option<Vec<Part>> {
    let mut parts = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        let end = rest
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(rest.len());
        let (number, tail) = rest.split_at(end);
        let value: f64 = number.parse().ok()?;
        let mut chars = tail.chars();
        let unit = match chars.next() {
            Some('h') => Some(Unit::Hours),
            Some('m') => Some(Unit::Minutes),
            Some('d') => Some(Unit::Days),
            Some(_) => return None,
            None => None,
        };
        parts.push(Part {
            value,
            unit,
            integer: !number.contains('.'),
        });
        rest = if unit.is_some() { chars.as_str() } else { "" };
    }
    Some(parts)
}

fn parts_secs(parts: &[Part]) -> Option<u64> {
    let mut total = 0.0;
    let mut seen: Vec<Unit> = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        let last = index + 1 == parts.len();
        let unit = match part.unit {
            Some(unit) => unit,
            None if last && part.integer => Unit::Minutes,
            None => return None,
        };
        if seen.contains(&unit) {
            return None;
        }
        seen.push(unit);
        total += part.value * unit_secs(unit);
    }
    if !total.is_finite() || total > MAX_SECS as f64 {
        return None;
    }
    Some(total.round() as u64)
}

fn unit_secs(unit: Unit) -> f64 {
    match unit {
        Unit::Hours => HOUR,
        Unit::Minutes => MINUTE,
        Unit::Days => HOUR * WORK_DAY_HOURS,
    }
}

/// The text that `parse_duration` reads back to the same value, for pre-filling the input.
pub fn input_text(secs: u64) -> String {
    let (hours, minutes) = (secs / 3600, (secs % 3600) / 60);
    match (hours, minutes) {
        (0, minutes) => format!("{minutes}m"),
        (hours, 0) => format!("{hours}h"),
        (hours, minutes) => format!("{hours}h{minutes:02}"),
    }
}
