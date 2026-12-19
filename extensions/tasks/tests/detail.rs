//! The detail card and the row menu, through the real `App`.
//! Monday 2026-11-30 10:00 (UTC-3); the task starts in the Todas view without a date.

mod common;

use common::{Harness, buttons, items, texts};
use postil_sdk::{Card, Component, Event, MarkdownDoc};

fn open(h: &mut Harness, text: &str, title: &str) -> Card {
    h.switch_to("todas");
    h.add(text);
    let id = h.task(title).id;
    h.send(Event::ItemClicked(id))
}

fn input_value(card: &Card, id: &str) -> String {
    card.body
        .iter()
        .find_map(|component| match component {
            Component::Input(spec) if spec.id == id => Some(spec.value.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no input {id}"))
}

fn markdown(card: &Card) -> MarkdownDoc {
    card.body
        .iter()
        .find_map(|component| match component {
            Component::Markdown(doc) => Some(doc.clone()),
            _ => None,
        })
        .expect("markdown")
}

fn active(card: &Card) -> Vec<String> {
    buttons(card)
        .into_iter()
        .filter(|button| button.active)
        .map(|button| button.id)
        .collect()
}

fn date_of(h: &Harness, title: &str) -> Option<String> {
    h.task(title).date.map(|date| date.to_string())
}

#[test]
fn date_shortcuts() {
    let mut h = Harness::new();
    let card = open(&mut h, "Relatório", "Relatório");
    assert_eq!(texts(&card)[0], "Sem prazo");
    assert!(active(&card).contains(&"date:none".to_owned()));

    let card = h.action("date:today");
    assert_eq!(date_of(&h, "Relatório").as_deref(), Some("2026-11-30"));
    assert_eq!(texts(&card)[0], "Prazo: Hoje");
    assert!(active(&card).contains(&"date:today".to_owned()));
    h.action("date:tomorrow");
    assert_eq!(date_of(&h, "Relatório").as_deref(), Some("2026-12-01"));
    h.action("date:weekend");
    assert_eq!(date_of(&h, "Relatório").as_deref(), Some("2026-12-05"));
    h.action("date:nextweek");
    assert_eq!(date_of(&h, "Relatório").as_deref(), Some("2026-12-07"));
}

#[test]
fn no_date_clears_date_time_and_reminders() {
    let mut h = Harness::new();
    open(&mut h, "Relatório hoje às 14h e 16h", "Relatório");
    let card = h.action("date:none");
    let task = h.task("Relatório");
    assert!(task.date.is_none() && task.time.is_none() && task.reminders.is_empty());
    assert_eq!(input_value(&card, "time"), "");
}

#[test]
fn other_date_input_uses_the_parser_and_complains_when_lost() {
    let mut h = Harness::new();
    open(&mut h, "Relatório", "Relatório");
    let card = h.submit("date", "sexta 9h");
    let task = h.task("Relatório");
    assert_eq!(task.date.expect("date").to_string(), "2026-12-04");
    assert_eq!(task.time.expect("time").to_string(), "09:00");
    assert_eq!(input_value(&card, "time"), "09:00");
    assert_eq!(input_value(&card, "date"), "");
    assert_eq!(card.notice.expect("notice").text, "Prazo: Sexta · 09:00");

    let card = h.submit("date", "blá blá");
    assert_eq!(card.notice.expect("notice").text, "Não entendi a data");
    assert_eq!(date_of(&h, "Relatório").as_deref(), Some("2026-12-04"));

    h.submit("date", "em 3 dias");
    assert_eq!(date_of(&h, "Relatório").as_deref(), Some("2026-12-03"));
    assert_eq!(
        h.task("Relatório").time.expect("time").to_string(),
        "09:00",
        "time kept"
    );
}

#[test]
fn time_input_accepts_hours_clears_and_gives_a_dateless_task_a_date() {
    let mut h = Harness::new();
    open(&mut h, "Relatório", "Relatório");
    let card = h.submit("time", "15h30");
    let task = h.task("Relatório");
    assert_eq!(task.time.expect("time").to_string(), "15:30");
    assert_eq!(task.date.expect("date").to_string(), "2026-11-30");
    assert_eq!(input_value(&card, "time"), "15:30");

    h.submit("time", "9");
    assert_eq!(h.task("Relatório").time.expect("time").to_string(), "09:00");
    assert_eq!(
        date_of(&h, "Relatório").as_deref(),
        Some("2026-11-30"),
        "date kept"
    );

    let card = h.submit("time", "abc");
    assert!(
        card.notice
            .expect("notice")
            .text
            .starts_with("Não entendi a hora")
    );
    assert_eq!(h.task("Relatório").time.expect("time").to_string(), "09:00");

    h.submit("time", "  ");
    assert!(h.task("Relatório").time.is_none());
}

#[test]
fn reminders_are_added_merged_and_removed() {
    let mut h = Harness::new();
    open(&mut h, "Relatório amanhã", "Relatório");
    let card = h.submit("reminders", "10h, 12h30");
    let task = h.task("Relatório");
    assert_eq!(task.time.expect("time").to_string(), "10:00");
    let times: Vec<String> = task.reminders.iter().map(ToString::to_string).collect();
    assert_eq!(times, ["10:00", "12:30"]);
    let ids: Vec<String> = buttons(&card).into_iter().map(|button| button.id).collect();
    assert!(ids.contains(&"reminder-remove:12:30".to_owned()));

    h.submit("reminders", "18:00");
    assert_eq!(h.task("Relatório").reminders.len(), 3);

    h.action("reminder-remove:12:30");
    assert_eq!(h.task("Relatório").reminders.len(), 2);
    h.action("reminder-remove:18:00");
    let task = h.task("Relatório");
    assert!(task.reminders.is_empty(), "a single time is just the time");
    assert_eq!(task.time.expect("time").to_string(), "10:00");
    h.action("reminder-remove:10:00");
    assert!(h.task("Relatório").time.is_none());

    let card = h.submit("reminders", "xyz");
    assert!(
        card.notice
            .expect("notice")
            .text
            .starts_with("Não entendi os horários")
    );
}

#[test]
fn reminders_on_a_dateless_task_give_it_today() {
    let mut h = Harness::new();
    open(&mut h, "Relatório", "Relatório");
    h.submit("reminders", "11h");
    let task = h.task("Relatório");
    assert_eq!(task.date.expect("date").to_string(), "2026-11-30");
    assert_eq!(task.time.expect("time").to_string(), "11:00");
}

#[test]
fn priority_color_repeat_and_event() {
    let mut h = Harness::new();
    let card = open(&mut h, "Relatório", "Relatório");
    assert!(active(&card).contains(&"priority:4".to_owned()));
    let card = h.action("priority:2");
    assert_eq!(h.task("Relatório").priority, 2);
    assert!(active(&card).contains(&"priority:2".to_owned()));
    h.action("priority:9");
    assert_eq!(h.task("Relatório").priority, 2, "unknown level is ignored");

    h.action("color:roxo");
    assert_eq!(h.task("Relatório").color.as_deref(), Some("roxo"));
    h.action("color:xyz");
    assert_eq!(h.task("Relatório").color.as_deref(), Some("roxo"));
    h.action("color:none");
    assert!(h.task("Relatório").color.is_none());

    let card = h.action("repeat:uteis");
    let task = h.task("Relatório");
    assert!(task.repeat.is_some());
    assert_eq!(
        task.date.expect("date").to_string(),
        "2026-11-30",
        "repeat gives a start date"
    );
    assert!(active(&card).contains(&"repeat:uteis".to_owned()));
    h.action("repeat:none");
    assert!(h.task("Relatório").repeat.is_none());

    h.action("event");
    assert!(h.task("Relatório").event);
    h.action("event");
    assert!(!h.task("Relatório").event);
}

#[test]
fn title_and_description_are_saved_as_typed() {
    let mut h = Harness::new();
    let card = open(&mut h, "Relatório", "Relatório");
    assert_eq!(input_value(&card, "title"), "Relatório");
    assert!(markdown(&card).editable);

    let card = h.type_in("title", "Relatório final");
    assert_eq!(h.task("Relatório final").title, "Relatório final");
    assert_eq!(input_value(&card, "title"), "Relatório final");
    let card = h.type_in("title", "");
    assert_eq!(
        h.task("Relatório final").title,
        "Relatório final",
        "never saved empty"
    );
    assert_eq!(input_value(&card, "title"), "", "the draft stays as typed");

    let card = h.send(Event::TextChanged("# Passos\n- um\n- dois".to_owned()));
    assert_eq!(
        h.task("Relatório final").description,
        "# Passos\n- um\n- dois"
    );
    assert_eq!(markdown(&card).source, "# Passos\n- um\n- dois");

    let card = h.action("toggle-edit");
    assert!(!markdown(&card).editable);
    assert!(markdown(&card).toggle_action.is_some());
}

#[test]
fn completing_or_deleting_in_the_detail_returns_to_the_list() {
    let mut h = Harness::new();
    open(&mut h, "Relatório", "Relatório");
    let card = h.action("complete");
    assert!(h.task("Relatório").done);
    assert!(!items(&card).is_empty() || card.notice.is_some());
    assert_eq!(card.notice.expect("notice").text, "Tarefa concluída");

    let id = h.task("Relatório").id;
    h.send(Event::ItemClicked(id));
    let card = h.action("complete");
    assert!(!h.task("Relatório").done, "reopened");
    assert!(card.notice.is_none());

    let id = h.task("Relatório").id;
    h.send(Event::ItemClicked(id));
    let card = h.action("delete");
    assert!(h.tasks().is_empty());
    assert_eq!(card.notice.expect("notice").text, "Tarefa apagada");
    h.action("undo");
    assert_eq!(h.tasks().len(), 1);
}

#[test]
fn alt_arrows_walk_through_the_current_view() {
    let mut h = Harness::new();
    h.switch_to("todas");
    h.add("Alfa hoje 8h");
    h.add("Beta hoje 9h");
    h.add("Gama amanhã");
    let id = h.task("Beta").id;
    h.send(Event::ItemClicked(id));
    let title = |card: &Card| input_value(card, "title");
    assert_eq!(title(&h.action("next")), "Gama");
    assert_eq!(title(&h.action("next")), "Gama", "stops at the end");
    assert_eq!(title(&h.action("previous")), "Beta");
    assert_eq!(title(&h.action("previous")), "Alfa");
    assert_eq!(title(&h.action("previous")), "Alfa", "stops at the start");
}
