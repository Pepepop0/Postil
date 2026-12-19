//! Completing, reopening, deleting and undoing through the real `App`.
//! Monday 2026-11-30 10:00 (UTC-3).

mod common;

use common::{FakeStorage, Harness, field, headings, item_by_title, titles};
use postil_sdk::Event;

fn toggle(h: &mut Harness, title: &str) -> postil_sdk::Card {
    let id = h.task(title).id;
    h.send(Event::ItemToggled(id))
}

#[test]
fn checkbox_toggle_completes() {
    let mut h = Harness::new();
    let card = h.add("Pagar conta p2");
    let row = item_by_title(&card, "Pagar conta");
    let checkbox = row.checkbox.expect("checkbox");
    assert!(!checkbox.checked);
    assert_eq!(checkbox.color.as_deref(), Some("laranja"), "priority color");

    let card = toggle(&mut h, "Pagar conta");
    let task = h.task("Pagar conta");
    assert!(task.done);
    assert_eq!(task.done_at, Some(h.clock.get()));
    assert_eq!(headings(&card), ["Concluídas hoje · 1"]);
    assert!(
        item_by_title(&card, "Pagar conta")
            .checkbox
            .expect("checkbox")
            .checked
    );
    let notice = card.notice.expect("notice");
    assert_eq!(notice.text, "Tarefa concluída");
    assert_eq!(notice.action.expect("action").id, "undo");

    let card = toggle(&mut h, "Pagar conta");
    assert!(!h.task("Pagar conta").done);
    assert!(h.task("Pagar conta").done_at.is_none());
    assert_eq!(headings(&card), ["Hoje · 1"]);
    assert!(card.notice.is_none(), "reopening has no undo");
}

#[test]
fn undo_complete_restores_state() {
    let mut h = Harness::new();
    h.add("Pagar conta");
    let before = h.task("Pagar conta");
    toggle(&mut h, "Pagar conta");
    assert!(h.task("Pagar conta").done);
    let card = h.action("undo");
    assert_eq!(h.task("Pagar conta"), before);
    assert!(card.notice.is_none());
    h.action("undo");
    assert_eq!(h.task("Pagar conta"), before, "a second undo does nothing");
}

#[test]
fn undo_of_a_repeating_task_restores_the_old_date() {
    let mut h = Harness::new();
    h.add("Academia toda segunda 7h");
    let before = h.task("Academia");
    assert_eq!(before.date.expect("date").to_string(), "2026-11-30");

    let card = toggle(&mut h, "Academia");
    let after = h.task("Academia");
    assert_eq!(after.date.expect("date").to_string(), "2026-12-07");
    assert!(!after.done);
    assert_eq!(
        card.notice.expect("notice").text,
        "Feita! Próxima: 7 dez · 07:00"
    );

    h.action("undo");
    assert_eq!(h.task("Academia"), before);
}

#[test]
fn delete_asks_for_undo_and_brings_the_task_back_in_place() {
    let mut h = Harness::new();
    for text in ["Alfa", "Beta", "Gama"] {
        h.add(text);
    }
    let id = h.task("Beta").id;
    let card = h.send(Event::ItemMenu(field(&id, "delete")));
    assert_eq!(card.notice.expect("notice").text, "Tarefa apagada");
    let stored: Vec<String> = h.tasks().into_iter().map(|task| task.title).collect();
    assert_eq!(stored, ["Alfa", "Gama"]);

    h.action("undo");
    let stored: Vec<String> = h.tasks().into_iter().map(|task| task.title).collect();
    assert_eq!(stored, ["Alfa", "Beta", "Gama"]);
}

#[test]
fn a_newer_change_replaces_the_undo() {
    let mut h = Harness::new();
    h.add("Alfa");
    h.add("Beta");
    toggle(&mut h, "Alfa");
    toggle(&mut h, "Beta");
    h.action("undo");
    assert!(h.task("Alfa").done, "only the last change is undone");
    assert!(!h.task("Beta").done);
}

#[test]
fn tasks_survive_a_restart() {
    let storage = FakeStorage::default();
    let mut h = Harness::over(storage.clone(), &[]);
    h.add("Ligar pro João amanhã 15h p1 #vermelho");
    let saved = h.task("Ligar pro João");
    let restarted = Harness::over(storage, &[]);
    assert_eq!(restarted.task("Ligar pro João"), saved);
    assert_eq!(saved.priority, 1);
    assert_eq!(saved.color.as_deref(), Some("vermelho"));
}

#[test]
fn unreadable_file_starts_empty_with_a_warning_and_keeps_a_copy() {
    let storage = FakeStorage::default();
    storage.put("tasks.json", "{ não é json");
    let mut h = Harness::over(storage.clone(), &[]);
    let card = h.refresh();
    assert!(titles(&card).is_empty());
    let warning = common::texts(&card)
        .into_iter()
        .find(|text| text.starts_with("Aviso:"));
    assert!(warning.expect("warning").contains("tasks.corrupt.json"));
    assert_eq!(
        storage.text("tasks.corrupt.json").as_deref(),
        Some("{ não é json")
    );

    h.add("Nova");
    assert_eq!(h.tasks().len(), 1);
    assert_eq!(
        storage.text("tasks.corrupt.json").as_deref(),
        Some("{ não é json")
    );
}

#[test]
fn completed_in_today_can_be_turned_off() {
    let mut h = Harness::with_config(&[("completed_in_today", "false")]);
    h.add("Pagar conta");
    let card = toggle(&mut h, "Pagar conta");
    assert!(headings(&card).is_empty());
    let card = h.switch_to("concluidas");
    assert_eq!(titles(&card), ["Pagar conta"]);
}

#[test]
fn past_event_moves_to_done_and_a_repeating_one_stays() {
    let storage = FakeStorage::default();
    storage.put(
        "tasks.json",
        r#"{"version":1,"tasks":[
            {"id":"a","title":"Festa","date":"2026-11-29","event":true,"created":1},
            {"id":"b","title":"Aula","date":"2026-11-29","event":true,"repeat":"diario","created":2}]}"#,
    );
    let mut h = Harness::over(storage, &[]);
    h.switch_to("todas");
    let card = h.refresh();
    assert_eq!(titles(&card), ["Aula"]);
    let card = h.switch_to("concluidas");
    assert_eq!(titles(&card), ["Festa"]);
    assert_eq!(headings(&card), ["Eventos passados · 1"]);
}
