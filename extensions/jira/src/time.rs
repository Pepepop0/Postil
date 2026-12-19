//! Local-time labels and Jira timestamp parsing. Days come from a fixed UTC offset given by the host.

const MONTHS: [&str; 12] = [
    "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
];
const WEEKDAYS: [&str; 7] = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];

#[derive(Debug, Clone, Copy)]
pub struct Local {
    pub now: u64,
    pub offset: i32,
}

fn signed(secs: u64) -> i64 {
    i64::try_from(secs).unwrap_or(i64::MAX)
}

/// Days since 1970-01-01 to (year, month index, day) in the proleptic Gregorian calendar.
fn civil(days: i64) -> (i64, usize, i64) {
    let z = days.saturating_add(719_468);
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, usize::try_from(month - 1).unwrap_or(0), day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `yyyy-MM-dd` for a local day number.
pub fn ymd(day: i64) -> String {
    let (year, month, day) = civil(day);
    format!("{year:04}-{:02}-{day:02}", month + 1)
}

/// The Monday of the week holding `day`.
pub fn monday_of(day: i64) -> i64 {
    day.saturating_sub(day.saturating_add(3).rem_euclid(7))
}

impl Local {
    pub fn day(&self, secs: u64) -> i64 {
        signed(secs)
            .saturating_add(i64::from(self.offset))
            .div_euclid(86_400)
    }

    pub fn today(&self) -> i64 {
        self.day(self.now)
    }

    /// Unix seconds of local midnight of `day`.
    pub fn day_start(&self, day: i64) -> u64 {
        let secs = day
            .saturating_mul(86_400)
            .saturating_sub(i64::from(self.offset));
        u64::try_from(secs).unwrap_or(0)
    }

    /// Jira's worklog `started` format in the local offset: `2025-11-03T09:00:00.000-0300`.
    pub fn started_text(&self, secs: u64) -> String {
        let local = signed(secs).saturating_add(i64::from(self.offset));
        let (year, month, day) = civil(local.div_euclid(86_400));
        let time = local.rem_euclid(86_400);
        let sign = if self.offset < 0 { '-' } else { '+' };
        let zone = self.offset.unsigned_abs();
        format!(
            "{year:04}-{:02}-{day:02}T{:02}:{:02}:{:02}.000{sign}{:02}{:02}",
            month + 1,
            time / 3600,
            (time % 3600) / 60,
            time % 60,
            zone / 3600,
            (zone % 3600) / 60
        )
    }

    pub fn date(&self, then: u64) -> String {
        self.day_date(self.day(then))
    }

    /// `3 nov`, with the year when it is not the current one.
    pub fn day_date(&self, day: i64) -> String {
        let (year, month, number) = civil(day);
        let (this_year, _, _) = civil(self.today());
        if year == this_year {
            return format!("{number} {}", MONTHS[month]);
        }
        format!("{number} {} {year}", MONTHS[month])
    }

    /// `Seg 3 nov`.
    pub fn day_title(&self, day: i64) -> String {
        let weekday = usize::try_from(day.saturating_add(4).rem_euclid(7)).unwrap_or(0);
        format!("{} {}", WEEKDAYS[weekday], self.day_date(day))
    }

    /// `agora`, `há 5 min`, `há 3 h`, `ontem`, `3 nov`.
    pub fn relative(&self, then: u64) -> String {
        let age = self.now.saturating_sub(then);
        if age < 60 {
            return "agora".to_owned();
        }
        if age < 3600 {
            return format!("há {} min", age / 60);
        }
        match self.today() - self.day(then) {
            0 => format!("há {} h", age / 3600),
            1 => "ontem".to_owned(),
            _ => self.date(then),
        }
    }
}

/// Sums durations without overflowing on hostile values.
pub fn sum_seconds(values: impl Iterator<Item = u64>) -> u64 {
    values.fold(0, u64::saturating_add)
}

/// `1h 30m`, `2h`, `45m`; seconds only below one minute.
pub fn format_duration(secs: u64) -> String {
    let hours = secs / 3600;
    let minutes = (secs % 3600) / 60;
    match (hours, minutes) {
        (0, 0) if secs == 0 => "0m".to_owned(),
        (0, 0) => format!("{secs}s"),
        (hours, 0) => format!("{hours}h"),
        (0, minutes) => format!("{minutes}m"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

fn number(text: &str, from: usize, len: usize) -> Option<i64> {
    text.get(from..from + len)?.parse().ok()
}

fn zone_offset(zone: &str) -> Option<i64> {
    if zone == "Z" {
        return Some(0);
    }
    let sign = match zone.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let digits: String = zone[1..].chars().filter(|c| *c != ':').collect();
    if digits.len() != 4 {
        return None;
    }
    let hours = number(&digits, 0, 2)?;
    let minutes = number(&digits, 2, 2)?;
    Some(sign * (hours * 3600 + minutes * 60))
}

/// Parses `2025-11-03T14:22:11.123+0000` (also `Z` and `+00:00`) to Unix seconds.
pub fn parse_timestamp(text: &str) -> Option<u64> {
    let date_time = text.get(..19)?;
    let year = number(date_time, 0, 4)?;
    let month = number(date_time, 5, 2)?;
    let day = number(date_time, 8, 2)?;
    let (hour, minute, second) = (
        number(date_time, 11, 2)?,
        number(date_time, 14, 2)?,
        number(date_time, 17, 2)?,
    );
    let rest = text.get(19..)?;
    let zone_at = rest.find(['Z', '+', '-']).unwrap_or(rest.len());
    let zone = zone_offset(&rest[zone_at..])?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + hour * 3600 + minute * 60 + second - zone;
    u64::try_from(secs).ok()
}
