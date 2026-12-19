//! Natural-language task capture in Portuguese: `Ligar pro João amanhã 15h p1 #vermelho`
//! becomes a title, a date and time, a priority and a color. Words that are understood are
//! consumed; the rest is the title.

mod preview;
mod words;

pub use preview::preview;

use crate::date::{Date, Hm, Local};
use crate::palette;
use crate::task::{NO_PRIORITY, Repeat};
use words::{bare_hour, color_name, is_number, normalize, read_date, read_time, weekday};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parsed {
    pub title: String,
    pub date: Option<Date>,
    /// The earliest time found.
    pub time: Option<Hm>,
    /// Every time found, only when there are two or more.
    pub reminders: Vec<Hm>,
    pub priority: u8,
    pub color: Option<String>,
    pub repeat: Option<Repeat>,
}

struct Words<'a> {
    raw: Vec<&'a str>,
    norm: Vec<String>,
}

impl Words<'_> {
    fn at(&self, index: usize) -> &str {
        &self.norm[index]
    }

    fn after(&self, index: usize) -> Option<&str> {
        self.norm.get(index).map(String::as_str)
    }
}

struct Scan {
    today: Date,
    now: Hm,
    out: Parsed,
    times: Vec<Hm>,
    after_time: bool,
}

/// Reads `text` against the clock in `local` (for `hoje`, weekdays and times without a date).
pub fn parse(text: &str, local: Local) -> Parsed {
    let raw: Vec<&str> = text.split_whitespace().collect();
    let words = Words {
        norm: raw.iter().map(|word| normalize(word)).collect(),
        raw,
    };
    let mut scan = Scan {
        today: local.today(),
        now: local.time_now(),
        out: Parsed {
            title: String::new(),
            date: None,
            time: None,
            reminders: Vec::new(),
            priority: NO_PRIORITY,
            color: None,
            repeat: None,
        },
        times: Vec::new(),
        after_time: false,
    };
    let mut used = vec![false; words.raw.len()];
    let mut index = 0;
    while index < words.raw.len() {
        let consumed = scan.step(&words, index);
        used[index..index + consumed].fill(true);
        index += consumed.max(1);
    }
    scan.finish();
    let rest: Vec<&str> = (0..used.len())
        .filter(|index| !used[*index])
        .map(|index| words.raw[index])
        .collect();
    scan.out.title = rest.join(" ");
    scan.out
}

impl Scan {
    /// Tries each reading in turn on the word at `index`; returns how many words it used.
    fn step(&mut self, words: &Words, index: usize) -> usize {
        let after_time = std::mem::take(&mut self.after_time);
        self.recurrence(words, index)
            .or_else(|| self.tag(words, index))
            .or_else(|| self.date(words, index))
            .or_else(|| self.time(words, index, after_time))
            .unwrap_or(0)
    }

    fn recurrence(&mut self, words: &Words, index: usize) -> Option<usize> {
        let next = words.after(index + 1);
        let (repeat, consumed) = match (words.at(index), next) {
            ("todo" | "todos" | "toda" | "todas", Some(_)) => return self.every(words, index),
            ("diariamente" | "diario", _) => (Repeat::Daily, 1),
            ("semanalmente" | "semanal", _) => (Repeat::Weekly, 1),
            ("mensalmente" | "mensal", _) => (Repeat::Monthly, 1),
            ("dias" | "dia", Some("uteis" | "util")) => (Repeat::Weekdays, 2),
            _ => return None,
        };
        self.out.repeat = Some(repeat);
        Some(consumed)
    }

    /// `todo dia`, `todos os dias úteis`, `toda semana`, `todo mês`, `toda segunda`.
    fn every(&mut self, words: &Words, index: usize) -> Option<usize> {
        let mut at = index + 1;
        if matches!(words.after(at), Some("os" | "as")) {
            at += 1;
        }
        let (repeat, taken) = match (words.after(at)?, words.after(at + 1)) {
            ("dia" | "dias", Some("util" | "uteis")) => (Repeat::Weekdays, 2),
            ("dia" | "dias", _) => (Repeat::Daily, 1),
            ("semana" | "semanas", _) => (Repeat::Weekly, 1),
            ("mes" | "meses", _) => (Repeat::Monthly, 1),
            (name, _) => {
                let day = weekday(name)?;
                self.out.date = Some(self.today.next_weekday(day));
                (Repeat::Weekly, 1)
            }
        };
        self.out.repeat = Some(repeat);
        Some(at + taken - index)
    }

    /// Priority (`p1`..`p4`, `!1`..`!4`) and color (`#vermelho`, `#red`).
    fn tag(&mut self, words: &Words, index: usize) -> Option<usize> {
        let word = words.at(index);
        let mut chars = word.chars();
        if let (Some('p' | '!'), Some(level @ '1'..='4'), None) =
            (chars.next(), chars.next(), chars.next())
        {
            self.out.priority = u8::try_from(level.to_digit(10)?).ok()?;
            return Some(1);
        }
        let name = color_name(word.strip_prefix('#').filter(|name| !name.is_empty())?);
        if !palette::is_color(name) {
            return Some(0);
        }
        self.out.color = Some(name.to_owned());
        Some(1)
    }

    fn set_date(&mut self, date: Date, consumed: usize) -> Option<usize> {
        self.out.date = Some(date);
        Some(consumed)
    }

    fn date(&mut self, words: &Words, index: usize) -> Option<usize> {
        let today = self.today;
        let word = words.at(index);
        match (word, words.after(index + 1), words.after(index + 2)) {
            ("hoje" | "hj", ..) => self.set_date(today, 1),
            ("depois", Some("de"), Some("amanha" | "amn")) => self.set_date(today.plus_days(2), 3),
            ("amanha" | "amn", ..) => self.set_date(today.plus_days(1), 1),
            ("proxima" | "prox", Some("semana"), _) => {
                self.set_date(today.plus_days(1).next_weekday(2), 2)
            }
            ("fim", Some("de"), Some("semana")) => self.set_date(today.next_weekday(7), 3),
            ("fds", ..) => self.set_date(today.next_weekday(7), 1),
            ("em" | "daqui", Some(_), _) => Some(self.in_a_while(words, index)),
            ("dia", Some(day), _) if is_number(day) && matches!(day.parse(), Ok(1..=31)) => {
                Some(self.day_of_month(day.parse().unwrap_or(1)))
            }
            _ => {
                if let Some(day) = weekday(word) {
                    return self.set_date(today.next_weekday(day), 1);
                }
                let date = read_date(word, today)?;
                self.set_date(date, 1)
            }
        }
    }

    /// `em 3 dias`, `daqui a 2 semanas`, `em 1 mês` (a month is 30 days).
    fn in_a_while(&mut self, words: &Words, index: usize) -> usize {
        let mut at = index + 1;
        if words.at(index) == "daqui" && words.after(at) == Some("a") {
            at += 1;
        }
        let (Some(count), Some(unit)) = (words.after(at), words.after(at + 1)) else {
            return 0;
        };
        let step = match unit {
            _ if unit.starts_with("dia") => 1,
            _ if unit.starts_with("semana") => 7,
            _ if unit.starts_with("mes") => 30,
            _ => return 0,
        };
        let Some(count) = count
            .parse::<i64>()
            .ok()
            .filter(|_| is_number(count) && count.len() <= 4)
        else {
            return 0;
        };
        self.out.date = Some(self.today.plus_days(count * step));
        at + 2 - index
    }

    /// `dia 15`: the next 15th, today included, looking up to 13 months ahead and skipping
    /// months without that day.
    fn day_of_month(&mut self, day: u32) -> usize {
        let (mut year, mut month) = (self.today.year(), self.today.month());
        for _ in 0..13 {
            if let Some(date) = Date::from_ymd(year, month, day).filter(|d| *d >= self.today) {
                self.out.date = Some(date);
                return 2;
            }
            (year, month) = if month == 12 {
                (year + 1, 1)
            } else {
                (year, month + 1)
            };
        }
        0
    }

    fn push_time(&mut self, time: Hm, consumed: usize) -> Option<usize> {
        self.times.push(time);
        self.after_time = true;
        Some(consumed)
    }

    /// `15h`, `15h30`, `15:30`, `às 9`, `@ 9`, `as 9h`, and `e 12h` right after a time.
    fn time(&mut self, words: &Words, index: usize, after_time: bool) -> Option<usize> {
        let word = words.at(index);
        let next = words.after(index + 1);
        if word == "e" && after_time {
            let more = next.and_then(|next| {
                read_time(next).or_else(|| bare_hour(next).filter(|_| !self.times.is_empty()))
            });
            return self.push_time(more?, 2);
        }
        if matches!(word, "as" | "@")
            && let Some(time) = next.and_then(read_time)
        {
            return self.push_time(time, 2);
        }
        let accented = words.raw[index].to_lowercase() == "às";
        if (accented || word == "@")
            && let Some(time) = next.and_then(bare_hour)
        {
            return self.push_time(time, 2);
        }
        let time = read_time(word)?;
        self.push_time(time, 1)
    }

    /// Sorts the times and, with a time but no date or repeat, picks today (tomorrow when
    /// every time has passed).
    fn finish(&mut self) {
        self.times.sort();
        self.times.dedup();
        let (Some(first), Some(last)) = (self.times.first().copied(), self.times.last().copied())
        else {
            return;
        };
        self.out.time = Some(first);
        if self.times.len() > 1 {
            self.out.reminders = self.times.clone();
        }
        if self.out.date.is_none() && self.out.repeat.is_none() {
            let late = self.now > last;
            self.out.date = Some(self.today.plus_days(i64::from(late)));
        }
    }
}
