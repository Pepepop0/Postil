//! The row context menu, through the real `App`. Monday 2026-11-30 10:00 (UTC-3).

mod common;

use common::{Harness, field};
use postil_sdk::{Card, Event};

fn date_of(h: &Harness, title: &str) -> Option<String> {
    h.task(title).date.map(|date| date.to_string())
}

#[test]
fn row_menu_changes_priority_date_color_and_completes() {
    let mut h = Harness::new();
    h.switch_to("todas");
    h.add("Relatório");
    let id = h.task("Relatório").id;
    let menu = |h: &mut Harness, value: &str| h.send(Event::ItemMenu(field(&id, value)));

    menu(&mut h, "priority:1");
    menu(&mut h, "date:tomorrow");
    menu(&mut h, "color:azul");
    let task = h.task("Relatório");
    assert_eq!(task.priority, 1);
    assert_eq!(task.date.expect("date").to_string(), "2026-12-01");
    assert_eq!(task.color.as_deref(), Some("azul"));
    menu(&mut h, "date:nextweek");
    assert_eq!(date_of(&h, "Relatório").as_deref(), Some("2026-12-07"));
    menu(&mut h, "date:none");
    assert!(date_of(&h, "Relatório").is_none());
    menu(&mut h, "color:none");
    assert!(h.task("Relatório").color.is_none());

    let card = menu(&mut h, "complete");
    assert!(h.task("Relatório").done);
    assert!(card.notice.is_some());
    menu(&mut h, "unknown-entry");
}

#[test]
fn the_row_menu_offers_the_right_complete_label() {
    let mut h = Harness::new();
    let card = h.add("Comum");
    let label = |card: &Card, title: &str| {
        let row = common::item_by_title(card, title);
        row.menu.first().expect("menu").label.clone()
    };
    assert_eq!(label(&card, "Comum"), "Concluir");
    let card = h.add("Treino todo dia");
    assert_eq!(label(&card, "Treino"), "Feita (vai para a próxima)");
    let id = h.task("Comum").id;
    h.send(Event::ItemToggled(id));
    let card = h.refresh();
    assert_eq!(label(&card, "Comum"), "Reabrir");
}
