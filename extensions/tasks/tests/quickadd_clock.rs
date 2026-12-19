//! The parser against other clocks (other weekdays, late evening) and the preview line.

mod common;

use common::{OFFSET, at};
use tasks::date::Date;
use tasks::date::Local;
use tasks::quickadd::{parse, preview};

fn date(text: &str) -> Date {
    Date::try_from(text.to_owned()).expect("date")
}

fn local() -> Local {
    Local {
        now: at("2026-11-30", "10:00"),
        offset: OFFSET,
    }
}

#[test]
fn weekday_names_count_today() {
    let friday = Local {
        now: at("2026-12-04", "10:00"),
        offset: OFFSET,
    };
    assert_eq!(parse("X sexta", friday).date, Some(date("2026-12-04")));
    assert_eq!(parse("X fds", friday).date, Some(date("2026-12-05")));
    assert_eq!(
        parse("X próxima semana", friday).date,
        Some(date("2026-12-07"))
    );
    let saturday = Local {
        now: at("2026-12-05", "10:00"),
        offset: OFFSET,
    };
    assert_eq!(parse("X fds", saturday).date, Some(date("2026-12-05")));
    let monday = Local {
        now: at("2026-11-30", "10:00"),
        offset: OFFSET,
    };
    assert_eq!(
        parse("X próxima semana", monday).date,
        Some(date("2026-12-07"))
    );
}

#[test]
fn today_follows_the_offset_not_utc() {
    // 22:30 in UTC-3 is already the next day in UTC.
    let late = Local {
        now: at("2026-11-30", "22:30"),
        offset: OFFSET,
    };
    assert_eq!(parse("X hoje", late).date, Some(date("2026-11-30")));
    assert_eq!(parse("X 23h", late).date, Some(date("2026-11-30")));
    assert_eq!(parse("X 22h", late).date, Some(date("2026-12-01")));
}

#[test]
fn preview_lists_what_was_understood() {
    let line = |text: &str| preview(&parse(text, local()), local());
    assert_eq!(
        line("Ligar pro João amanhã 15h p1 #vermelho todo dia"),
        "Prazo: amanhã 15:00 · P1 · #vermelho · Todo dia"
    );
    assert_eq!(
        line("X hoje às 10h e 12h"),
        "Prazo: hoje 10:00 · Lembretes: 10:00, 12:00"
    );
    assert_eq!(line("X sexta"), "Prazo: sexta");
    assert_eq!(line("X 3/12/2027"), "Prazo: 3 dez 2027");
    assert_eq!(line("X p3"), "P3");
    assert_eq!(line("X todo dia 9h"), "Hora: 09:00 · Todo dia");
    assert!(line("Comprar pão").starts_with("Dica:"));
    assert!(line("").starts_with("Dica:"));
}
