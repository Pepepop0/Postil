//! The Portuguese parser against the old app's table and examples, with a fixed clock:
//! Monday 2026-11-30, 10:00 local (UTC-3).

mod common;

use common::{OFFSET, at};
use tasks::date::{Date, Hm, Local};
use tasks::quickadd::{Parsed, parse};
use tasks::task::Repeat;

fn local() -> Local {
    Local {
        now: at("2026-11-30", "10:00"),
        offset: OFFSET,
    }
}

fn date(text: &str) -> Date {
    Date::try_from(text.to_owned()).expect("date")
}

fn time(text: &str) -> Hm {
    Hm::try_from(text.to_owned()).expect("time")
}

/// A parse that understood nothing: only the title.
fn plain(title: &str) -> Parsed {
    Parsed {
        title: title.to_owned(),
        date: None,
        time: None,
        reminders: Vec::new(),
        priority: 4,
        color: None,
        repeat: None,
    }
}

fn date_of(text: &str) -> Option<Date> {
    parse(text, local()).date
}

#[test]
fn quickadd_matches_old_examples() {
    let call = parse("Ligar pro João amanhã 15h p1 #vermelho", local());
    let expected = Parsed {
        date: Some(date("2026-12-01")),
        time: Some(time("15:00")),
        priority: 1,
        color: Some("vermelho".to_owned()),
        ..plain("Ligar pro João")
    };
    assert_eq!(call, expected);
    assert_eq!(parse("Comprar pão", local()), plain("Comprar pão"));
    assert_eq!(parse("", local()), plain(""));
    assert_eq!(
        parse("Academia toda segunda 7h", local()),
        Parsed {
            date: Some(date("2026-11-30")),
            time: Some(time("07:00")),
            repeat: Some(Repeat::Weekly),
            ..plain("Academia")
        }
    );
    dates();
    times();
    repeats();
    tags();
    words_that_stay_in_the_title();
}

fn dates() {
    let cases = [
        ("X hoje", "2026-11-30"),
        ("X hj", "2026-11-30"),
        ("X amanhã", "2026-12-01"),
        ("X amn", "2026-12-01"),
        ("X AMANHÃ!", "2026-12-01"),
        ("X depois de amanhã", "2026-12-02"),
        ("X depois de amn", "2026-12-02"),
        ("X sexta", "2026-12-04"),
        ("X sexta-feira", "2026-12-04"),
        ("X segunda", "2026-11-30"),
        ("X segunda-feira", "2026-11-30"),
        ("X domingo", "2026-12-06"),
        ("X dom", "2026-12-06"),
        ("X ter", "2026-12-01"),
        ("X terça", "2026-12-01"),
        ("X sab", "2026-12-05"),
        ("X fim de semana", "2026-12-05"),
        ("X fds", "2026-12-05"),
        ("X próxima semana", "2026-12-07"),
        ("X prox semana", "2026-12-07"),
        ("X em 3 dias", "2026-12-03"),
        ("X em 1 dia", "2026-12-01"),
        ("X em 2 semanas", "2026-12-14"),
        ("X em 1 mês", "2026-12-30"),
        ("X em 2 meses", "2027-01-29"),
        ("X daqui 3 dias", "2026-12-03"),
        ("X daqui a 2 semanas", "2026-12-14"),
        ("X dia 30", "2026-11-30"),
        ("X dia 15", "2026-12-15"),
        ("X dia 31", "2026-12-31"),
        ("X 25/12", "2026-12-25"),
        ("X 15/11", "2027-11-15"),
        ("X 30/11", "2026-11-30"),
        ("X 25-12", "2026-12-25"),
        ("X 25/12/2026", "2026-12-25"),
        ("X 01-02-27", "2027-02-01"),
        ("X 1/2/2028", "2028-02-01"),
    ];
    for (text, expected) in cases {
        let parsed = parse(text, local());
        assert_eq!(parsed.date, Some(date(expected)), "{text}");
        assert_eq!(parsed.title, "X", "{text}");
    }
    for text in [
        "X 31/02",
        "X 32/01",
        "X 15/13",
        "X dia 32",
        "X dia",
        "X em dias",
        "X em",
    ] {
        assert_eq!(date_of(text), None, "{text}");
    }
    assert_eq!(parse("X dia 32", local()).title, "X dia 32");
    assert_eq!(parse("X 31/02", local()).title, "X 31/02");
}

fn times() {
    let cases = [
        ("X hoje 15h", "15:00"),
        ("X hoje 15h30", "15:30"),
        ("X hoje 15:30", "15:30"),
        ("X hoje 9h", "09:00"),
        ("X hoje às 9", "09:00"),
        ("X hoje às 9h", "09:00"),
        ("X hoje @ 9", "09:00"),
        ("X hoje @ 9h30", "09:30"),
        ("X hoje as 9h", "09:00"),
        ("X hoje às 23", "23:00"),
        ("X hoje 0h", "00:00"),
    ];
    for (text, expected) in cases {
        let parsed = parse(text, local());
        assert_eq!(parsed.time, Some(time(expected)), "{text}");
        assert_eq!(parsed.title, "X", "{text}");
        assert!(parsed.reminders.is_empty(), "{text}");
    }
    let invalid = parse("X hoje 25h", local());
    assert_eq!((invalid.time, invalid.title.as_str()), (None, "X 25h"));
    assert_eq!(parse("X hoje 12:60", local()).time, None);
    assert_eq!(parse("X hoje às 24", local()).time, None);
    assert_eq!(
        parse("revisar as 3 propostas", local()),
        plain("revisar as 3 propostas")
    );
    assert_eq!(parse("X às 3 propostas", local()).time, Some(time("03:00")));

    let several = parse("Tomar remédio hoje às 10h e 12h", local());
    assert_eq!(several.title, "Tomar remédio");
    assert_eq!(several.time, Some(time("10:00")));
    assert_eq!(several.reminders, [time("10:00"), time("12:00")]);
    let three = parse("X hoje 18:00 e 10h e 12h30", local());
    assert_eq!(
        three.reminders,
        [time("10:00"), time("12:30"), time("18:00")]
    );
    assert_eq!(three.title, "X");
    let bare = parse("X hoje às 10 e 12", local());
    assert_eq!(bare.reminders, [time("10:00"), time("12:00")]);

    no_date_time_goes_to_today_or_tomorrow();
}

/// Time without date or repeat: today unless every time already passed (it is 10:00).
fn no_date_time_goes_to_today_or_tomorrow() {
    assert_eq!(date_of("X 15h"), Some(date("2026-11-30")));
    assert_eq!(date_of("X 10h"), Some(date("2026-11-30")));
    assert_eq!(date_of("X 9h"), Some(date("2026-12-01")));
    assert_eq!(date_of("X 9h e 11h"), Some(date("2026-11-30")));
    assert_eq!(date_of("X todo dia 9h"), None);
    assert_eq!(date_of("X 9h sexta"), Some(date("2026-12-04")));
}

fn repeats() {
    let cases = [
        ("X todo dia", Repeat::Daily),
        ("X todos os dias", Repeat::Daily),
        ("X diariamente", Repeat::Daily),
        ("X diario", Repeat::Daily),
        ("X dias úteis", Repeat::Weekdays),
        ("X dia útil", Repeat::Weekdays),
        ("X todos os dias úteis", Repeat::Weekdays),
        ("X todo dia util", Repeat::Weekdays),
        ("X toda semana", Repeat::Weekly),
        ("X todas as semanas", Repeat::Weekly),
        ("X semanalmente", Repeat::Weekly),
        ("X semanal", Repeat::Weekly),
        ("X todo mês", Repeat::Monthly),
        ("X todos os meses", Repeat::Monthly),
        ("X mensalmente", Repeat::Monthly),
        ("X mensal", Repeat::Monthly),
    ];
    for (text, expected) in cases {
        let parsed = parse(text, local());
        assert_eq!(parsed.repeat, Some(expected), "{text}");
        assert_eq!(parsed.title, "X", "{text}");
        assert_eq!(parsed.date, None, "{text}");
    }
    let friday = parse("Treino toda sexta", local());
    assert_eq!(friday.repeat, Some(Repeat::Weekly));
    assert_eq!(friday.date, Some(date("2026-12-04")));
    assert_eq!(friday.title, "Treino");
    let dash = parse("Treino todo sábado", local());
    assert_eq!(dash.date, Some(date("2026-12-05")));
}

fn tags() {
    for text in [
        "X p1", "X p2", "X p3", "X p4", "X !1", "X !2", "X !3", "X !4",
    ] {
        let level = text.as_bytes()[text.len() - 1] - b'0';
        let parsed = parse(text, local());
        assert_eq!(parsed.priority, level, "{text}");
        assert_eq!(parsed.title, "X", "{text}");
    }
    assert_eq!(parse("X P1", local()).priority, 1);
    assert_eq!(parse("X p5", local()), plain("X p5"));
    let colors = [
        ("vermelho", "vermelho"),
        ("laranja", "laranja"),
        ("amarelo", "amarelo"),
        ("verde", "verde"),
        ("azul", "azul"),
        ("roxo", "roxo"),
        ("rosa", "rosa"),
        ("cinza", "cinza"),
        ("red", "vermelho"),
        ("orange", "laranja"),
        ("yellow", "amarelo"),
        ("green", "verde"),
        ("blue", "azul"),
        ("purple", "roxo"),
        ("pink", "rosa"),
        ("gray", "cinza"),
        ("grey", "cinza"),
        ("Vermelho", "vermelho"),
    ];
    for (word, id) in colors {
        let parsed = parse(&format!("X #{word}"), local());
        assert_eq!(parsed.color.as_deref(), Some(id), "{word}");
        assert_eq!(parsed.title, "X", "{word}");
    }
    assert_eq!(parse("X #inexistente", local()), plain("X #inexistente"));
    assert_eq!(parse("X #", local()), plain("X #"));
}

fn words_that_stay_in_the_title() {
    assert_eq!(parse("Pão e leite", local()), plain("Pão e leite"));
    assert_eq!(
        parse("Comprar todo o pão", local()),
        plain("Comprar todo o pão")
    );
    assert_eq!(parse("Ver a dia", local()), plain("Ver a dia"));
    assert_eq!(parse("Falar em breve", local()), plain("Falar em breve"));
    assert_eq!(
        parse("  espaços   extras  ", local()),
        plain("espaços extras")
    );
}
