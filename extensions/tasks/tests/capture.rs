//! The list card: quick add, preview line, view chips, focus and keyboard.
//! Monday 2026-11-30 10:00 (UTC-3).

mod common;

use common::{Harness, buttons, headings, item_by_title, items, texts, titles};
use postil_sdk::{Card, Component};

fn capture_autofocus(card: &Card) -> bool {
    card.body
        .iter()
        .find_map(|component| match component {
            Component::Input(spec) if spec.id == "capture" => Some(spec.autofocus),
            _ => None,
        })
        .expect("capture input")
}

fn capture_value(card: &Card) -> String {
    card.body
        .iter()
        .find_map(|component| match component {
            Component::Input(spec) if spec.id == "capture" => Some(spec.value.clone()),
            _ => None,
        })
        .expect("capture input")
}

#[test]
fn quick_add_in_today_view_gives_a_dateless_task_today() {
    let mut h = Harness::new();
    let card = h.add("Comprar pão");
    assert_eq!(
        h.task("Comprar pão").date.expect("date").to_string(),
        "2026-11-30"
    );
    assert_eq!(titles(&card), ["Comprar pão"]);
    assert_eq!(capture_value(&card), "");
    assert_eq!(
        card.notice.expect("notice").text,
        "Tarefa criada: Comprar pão · Hoje"
    );

    h.switch_to("agenda");
    h.add("Outra coisa");
    assert_eq!(
        h.task("Outra coisa").date.expect("date").to_string(),
        "2026-11-30"
    );
}

#[test]
fn quick_add_elsewhere_keeps_the_task_dateless_and_repeat_gets_a_start() {
    let mut h = Harness::new();
    h.switch_to("todas");
    let card = h.add("Algum dia");
    assert!(h.task("Algum dia").date.is_none());
    assert_eq!(headings(&card), ["Sem data · 1"]);

    h.add("Faxina dias úteis");
    let chore = h.task("Faxina");
    assert_eq!(chore.date.expect("date").to_string(), "2026-11-30");
    assert!(chore.repeat.is_some());
}

#[test]
fn quick_add_from_done_view_switches_to_all() {
    let mut h = Harness::new();
    h.switch_to("concluidas");
    let card = h.add("Nova coisa");
    assert_eq!(titles(&card), ["Nova coisa"]);
    let active: Vec<String> = buttons(&card)
        .into_iter()
        .filter(|button| button.active)
        .map(|button| button.label)
        .collect();
    assert_eq!(active, ["Todas (1)"]);
}

#[test]
fn quick_add_stores_everything_the_parser_found() {
    let mut h = Harness::new();
    h.add("Tomar remédio hoje às 10h e 12h p3 #azul todo dia");
    let task = h.task("Tomar remédio");
    assert_eq!(task.priority, 3);
    assert_eq!(task.color.as_deref(), Some("azul"));
    assert_eq!(task.time.expect("time").to_string(), "10:00");
    assert_eq!(task.reminders.len(), 2);
    assert!(task.repeat.is_some());
}

#[test]
fn blank_text_adds_nothing_and_an_empty_title_becomes_nova_tarefa() {
    let mut h = Harness::new();
    h.add("   ");
    assert!(h.storage.text("tasks.json").is_none());
    h.add("amanhã");
    let task = h.task("Nova tarefa");
    assert_eq!(task.date.expect("date").to_string(), "2026-12-01");
}

#[test]
fn preview_line_follows_the_text_being_typed() {
    let mut h = Harness::new();
    let card = h.refresh();
    assert!(texts(&card)[0].starts_with("Dica:"));
    let card = h.type_in("capture", "Ligar pro João amanhã 15h p1 #vermelho todo dia");
    assert_eq!(
        texts(&card)[0],
        "Prazo: amanhã 15:00 · P1 · #vermelho · Todo dia"
    );
    assert_eq!(
        capture_value(&card),
        "Ligar pro João amanhã 15h p1 #vermelho todo dia"
    );
}

#[test]
fn view_chips_show_counters_for_today_and_all() {
    let mut h = Harness::new();
    h.add("Hoje um");
    h.add("Hoje dois");
    h.switch_to("todas");
    h.add("Sem data");
    h.add("Depois amanhã");
    let labels: Vec<String> = buttons(&h.refresh())
        .into_iter()
        .map(|button| button.label)
        .collect();
    assert_eq!(
        labels,
        ["Hoje (2)", "Agenda", "Em breve", "Todas (4)", "Concluídas"]
    );
}

#[test]
fn rows_show_priority_date_and_overdue() {
    let mut h = Harness::new();
    h.switch_to("todas");
    h.add("Urgente hoje 15h p1 #verde");
    h.add("Velha 25/11/2026");
    let card = h.refresh();
    let urgent = item_by_title(&card, "Urgente");
    assert_eq!(urgent.badge.as_deref(), Some("P1"));
    assert_eq!(urgent.meta.as_deref(), Some("Hoje · 15:00"));
    assert_eq!(urgent.color.as_deref(), Some("verde"));
    assert_eq!(
        urgent.checkbox.expect("checkbox").color.as_deref(),
        Some("vermelho")
    );
    let late = item_by_title(&card, "Velha");
    assert_eq!(late.meta.as_deref(), Some("25 nov · atrasada"));
    assert!(late.badge.is_none());
}

#[test]
fn capture_focus_only_in_the_card_that_answers_the_action() {
    let mut h = Harness::new();
    let first = h.refresh();
    assert!(
        !capture_autofocus(&first),
        "already consumed by the init card"
    );
    let card = h.action("focus-capture");
    assert!(capture_autofocus(&card));
    let card = h.type_in("capture", "a");
    assert!(!capture_autofocus(&card));
    let card = h.action("focus-capture");
    assert!(capture_autofocus(&card), "flips false to true again");
}

#[test]
fn first_card_focuses_the_capture_input() {
    let storage = common::FakeStorage::default();
    let mut h = Harness::over(storage, &[]);
    let card = h.init(&[]);
    assert!(capture_autofocus(&card));
}

#[test]
fn cards_ask_for_a_refresh_every_30_seconds() {
    let mut h = Harness::new();
    assert_eq!(h.refresh().refresh_secs, Some(30));
    h.add("X");
    let id = h.task("X").id;
    let card = h.send(postil_sdk::Event::ItemClicked(id));
    assert_eq!(card.refresh_secs, Some(30));
}

#[test]
fn keyboard_moves_selection_opens_completes_and_deletes() {
    let mut h = Harness::new();
    for text in ["Um 8h", "Dois 9h", "Três 11h"] {
        h.add(&format!("{text} hoje"));
    }
    let selected = |card: &Card| -> Vec<String> {
        items(card)
            .into_iter()
            .filter(|item| item.selected)
            .map(|item| item.title)
            .collect()
    };
    assert_eq!(selected(&h.action("select-down")), ["Um"]);
    assert_eq!(selected(&h.action("select-down")), ["Dois"]);
    assert_eq!(selected(&h.action("select-down")), ["Três"]);
    assert_eq!(
        selected(&h.action("select-down")),
        ["Três"],
        "stops at the end"
    );
    assert_eq!(selected(&h.action("select-up")), ["Dois"]);

    h.action("complete-selected");
    assert!(h.task("Dois").done);
    assert_eq!(
        selected(&h.action("select-up")),
        ["Três"],
        "finished rows come last"
    );
    assert_eq!(selected(&h.action("select-up")), ["Um"]);
    let card = h.action("delete-selected");
    assert_eq!(titles(&card), ["Três", "Dois"]);
    assert!(selected(&card).is_empty());
    let card = h.action("select-down");
    assert_eq!(selected(&card), ["Três"]);
    let card = h.action("escape");
    assert!(selected(&card).is_empty());
}

#[test]
fn enter_opens_the_selected_task_and_escape_comes_back() {
    let mut h = Harness::new();
    h.add("Abrir esta");
    h.action("select-down");
    let card = h.action("open-selected");
    assert!(items(&card).is_empty(), "detail has no list");
    let card = h.action("back");
    assert_eq!(titles(&card), ["Abrir esta"]);
    assert!(
        capture_autofocus(&card),
        "capture is focused after coming back"
    );
}
