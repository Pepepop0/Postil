//! Local-time labels. Days are computed from a fixed UTC offset given by the host.

const MONTHS: [&str; 12] = [
    "jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez",
];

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
    let z = days + 719_468;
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

impl Local {
    fn day(&self, secs: u64) -> i64 {
        (signed(secs) + i64::from(self.offset)).div_euclid(86_400)
    }

    /// The local day number (days since 1970-01-01).
    pub fn today(&self) -> i64 {
        self.day(self.now)
    }

    fn days_ago(&self, then: u64) -> i64 {
        self.day(self.now) - self.day(then)
    }

    fn date(&self, then: u64) -> String {
        let (year, month, day) = civil(self.day(then));
        let (this_year, _, _) = civil(self.day(self.now));
        if year == this_year {
            return format!("{day} {}", MONTHS[month]);
        }
        format!("{day} {} {year}", MONTHS[month])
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
        match self.days_ago(then) {
            0 => format!("há {} h", age / 3600),
            1 => "ontem".to_owned(),
            _ => self.date(then),
        }
    }

    /// Group heading: `Hoje`, `Ontem` or the date.
    pub fn day_label(&self, then: u64) -> String {
        match self.days_ago(then) {
            0 => "Hoje".to_owned(),
            1 => "Ontem".to_owned(),
            _ => self.date(then),
        }
    }
}
