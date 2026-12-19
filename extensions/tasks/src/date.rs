//! Calendar days, times of day and the injected local clock. Every date rule takes a `Local`.

use std::fmt;

use serde::{Deserialize, Serialize};

const DAY_SECS: i64 = 86_400;

/// A local calendar day, counted from 1970-01-01. Serialized as `AAAA-MM-DD`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Date(i64);

fn civil(days: i64) -> (i64, u32, u32) {
    let z = days.saturating_add(719_468);
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (
        year,
        u32::try_from(month).unwrap_or(1),
        u32::try_from(day).unwrap_or(1),
    )
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = i64::from(month);
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

impl Date {
    /// `None` for a day that does not exist (month 13, 31 Feb...).
    pub fn from_ymd(year: i64, month: u32, day: u32) -> Option<Self> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || day == 0 {
            return None;
        }
        let date = Self(days_from_civil(year, month, day));
        (date.ymd() == (year, month, day)).then_some(date)
    }

    pub fn ymd(self) -> (i64, u32, u32) {
        civil(self.0)
    }

    pub fn year(self) -> i64 {
        self.ymd().0
    }

    pub fn month(self) -> u32 {
        self.ymd().1
    }

    pub fn day_of_month(self) -> u32 {
        self.ymd().2
    }

    pub fn plus_days(self, days: i64) -> Self {
        Self(self.0.saturating_add(days))
    }

    /// Whole days from `other` to `self`.
    pub fn since(self, other: Self) -> i64 {
        self.0 - other.0
    }

    /// 1 = Sunday ... 7 = Saturday.
    pub fn weekday(self) -> u32 {
        u32::try_from((self.0 + 4).rem_euclid(7)).unwrap_or(0) + 1
    }

    /// The first day on or after `self` falling on `weekday` (1 = Sunday ... 7 = Saturday).
    pub fn next_weekday(self, weekday: u32) -> Self {
        let ahead = (i64::from(weekday) - i64::from(self.weekday())).rem_euclid(7);
        self.plus_days(ahead)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (year, month, day) = self.ymd();
        write!(f, "{year:04}-{month:02}-{day:02}")
    }
}

impl From<Date> for String {
    fn from(date: Date) -> Self {
        date.to_string()
    }
}

impl TryFrom<String> for Date {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let invalid = || format!("invalid date '{text}'");
        let mut parts = text.split('-');
        let (Some(year), Some(month), Some(day), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(invalid());
        };
        let parsed = (year.parse(), month.parse(), day.parse());
        let (Ok(year), Ok(month), Ok(day)) = parsed else {
            return Err(invalid());
        };
        Self::from_ymd(year, month, day).ok_or_else(invalid)
    }
}

/// A time of day with minute precision. Serialized as `HH:MM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Hm(u16);

impl Hm {
    pub fn new(hour: u32, minute: u32) -> Option<Self> {
        if hour > 23 || minute > 59 {
            return None;
        }
        u16::try_from(hour * 60 + minute).ok().map(Self)
    }

    pub fn hour(self) -> u32 {
        u32::from(self.0) / 60
    }
}

impl fmt::Display for Hm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl From<Hm> for String {
    fn from(time: Hm) -> Self {
        time.to_string()
    }
}

impl TryFrom<String> for Hm {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let invalid = || format!("invalid time '{text}'");
        let (hour, minute) = text.split_once(':').ok_or_else(invalid)?;
        let (Ok(hour), Ok(minute)) = (hour.parse(), minute.parse()) else {
            return Err(invalid());
        };
        Self::new(hour, minute).ok_or_else(invalid)
    }
}

/// The clock every date rule reads: Unix seconds now and the fixed UTC offset from `init`.
#[derive(Debug, Clone, Copy)]
pub struct Local {
    pub now: u64,
    pub offset: i32,
}

fn signed(secs: u64) -> i64 {
    i64::try_from(secs).unwrap_or(i64::MAX)
}

impl Local {
    fn local_secs(&self, secs: u64) -> i64 {
        signed(secs).saturating_add(i64::from(self.offset))
    }

    /// The local day a Unix timestamp falls on.
    pub fn day_of(&self, secs: u64) -> Date {
        Date(self.local_secs(secs).div_euclid(DAY_SECS))
    }

    pub fn today(&self) -> Date {
        self.day_of(self.now)
    }

    pub fn time_now(&self) -> Hm {
        let minutes = self.local_secs(self.now).rem_euclid(DAY_SECS) / 60;
        Hm(u16::try_from(minutes).unwrap_or(0))
    }

    /// Unix seconds of `day` at `time` local (may be negative before 1970).
    pub fn instant(&self, day: Date, time: Hm) -> i64 {
        day.0 * DAY_SECS + i64::from(time.0) * 60 - i64::from(self.offset)
    }
}
