//! Word-level readers of the natural-language parser: accents, times, dates, weekdays.

use crate::date::{Date, Hm};

/// Lowercase, accents removed, trailing `.,;!?` dropped.
pub fn normalize(word: &str) -> String {
    let plain: String = word.to_lowercase().chars().map(strip_accent).collect();
    plain.trim_end_matches(['.', ',', ';', '!', '?']).to_owned()
}

fn strip_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

/// Weekday of a normalized word, 1 = Sunday ... 7 = Saturday.
pub fn weekday(word: &str) -> Option<u32> {
    Some(match word {
        "domingo" | "dom" => 1,
        "segunda" | "seg" | "segunda-feira" => 2,
        "terca" | "ter" | "terca-feira" => 3,
        "quarta" | "qua" | "quarta-feira" => 4,
        "quinta" | "qui" | "quinta-feira" => 5,
        "sexta" | "sex" | "sexta-feira" => 6,
        "sabado" | "sab" => 7,
        _ => return None,
    })
}

/// A palette id for a color word, accepting the English names.
pub fn color_name(word: &str) -> &str {
    match word {
        "red" => "vermelho",
        "orange" => "laranja",
        "yellow" => "amarelo",
        "green" => "verde",
        "blue" => "azul",
        "purple" => "roxo",
        "pink" => "rosa",
        "gray" | "grey" => "cinza",
        other => other,
    }
}

pub fn is_number(word: &str) -> bool {
    !word.is_empty() && word.chars().all(|c| c.is_ascii_digit())
}

fn number(digits: &str) -> Option<u32> {
    if digits.len() > 4 || !is_number(digits) {
        return None;
    }
    digits.parse().ok()
}

/// A bare hour `0..=23` (`9` in `às 9`).
pub fn bare_hour(word: &str) -> Option<Hm> {
    Hm::new(number(word)?, 0)
}

/// `15h`, `15h30` or `15:30`; hours above 23 and minutes above 59 are not times.
pub fn read_time(word: &str) -> Option<Hm> {
    let (hour, minute) = match word.split_once('h') {
        Some((hour, "")) => (hour, "0"),
        Some((hour, minute)) if minute.len() == 2 => (hour, minute),
        Some(_) => return None,
        None => word
            .split_once(':')
            .filter(|(_, minute)| minute.len() == 2)?,
    };
    if !(1..=2).contains(&hour.len()) {
        return None;
    }
    Hm::new(number(hour)?, number(minute)?)
}

/// `dd/mm`, `dd-mm`, `dd/mm/aa` or `dd/mm/aaaa`. Without a year, a date already past is next year's.
pub fn read_date(word: &str, today: Date) -> Option<Date> {
    let mut parts = word.split(['/', '-']);
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next());
    if parts.next().is_some() || !(1..=2).contains(&day.len()) || !(1..=2).contains(&month.len()) {
        return None;
    }
    let (day, month) = (number(day)?, number(month)?);
    let Some(year) = year else {
        let date = Date::from_ymd(today.year(), month, day)?;
        if date >= today {
            return Some(date);
        }
        return Date::from_ymd(today.year() + 1, month, day);
    };
    if !(2..=4).contains(&year.len()) {
        return None;
    }
    let year = i64::from(number(year)?);
    Date::from_ymd(if year < 100 { year + 2000 } else { year }, month, day)
}
