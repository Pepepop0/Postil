mod common;

use common::{
    Harness, START, card_button, chip_labels, ids, input, item, items, markdown, messages, texts,
};
use postil_sdk::DropPosition::{Before, Onto};
use postil_sdk::{Card, ColorStyle, Component, Event};

const DAY: u64 = 86_400;

fn color_style(card: &Card) -> ColorStyle {
    card.body
        .iter()
        .find_map(|component| match component {
            Component::Items(spec) => Some(spec.color_style),
            _ => None,
        })
        .expect("items component")
}

fn notes_with(h: &mut Harness, titles: &[&str]) {
    for title in titles {
        h.tick(100);
        h.make_note(title, title);
    }
}

fn folder_names(h: &Harness) -> Vec<String> {
    let folders = h.files.meta()["folders"].clone();
    let names = folders.as_array().expect("folders").iter();
    names
        .map(|f| f["name"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn filters_by_color() {
    let mut h = Harness::new();
    h.init();
    notes_with(&mut h, &["Alpha", "Bravo", "Charlie"]);
    h.menu("Alpha.md", "color:vermelho");
    h.menu("Bravo.md", "color:azul");
    let card = h.menu("Charlie.md", "color:vermelho");
    let labels = chip_labels(&card);
    assert_eq!(labels[labels.len() - 2..], ["vermelho (2)", "azul (1)"]);

    let card = h.action("chip:color:vermelho");
    assert_eq!(ids(&card), ["Charlie.md", "Alpha.md"]);
    assert!(
        common::chips(&card)
            .iter()
            .any(|c| c.id == "chip:color:vermelho" && c.active)
    );
    assert_eq!(ids(&h.input("search", "alpha")), ["Alpha.md"]);
    h.input("search", "");

    h.action("folder-new");
    h.submit("new-folder", "Pasta");
    h.menu("Alpha.md", "move:f1");
    assert_eq!(ids(&h.action("chip:folder:f1")), ["Alpha.md"]);
    assert!(ids(&h.action("chip:none")).contains(&"Charlie.md".to_owned()));

    let card = h.action("chip:color:vermelho");
    assert_eq!(ids(&card).len(), 2);
    assert_eq!(ids(&h.action("chip:all")).len(), 3);
    h.action("chip:color:azul");
    let card = h.menu("Bravo.md", "color:none");
    assert_eq!(
        ids(&card).len(),
        3,
        "a filter on an unused color is dropped"
    );
}

#[test]
fn color_names_and_style_from_config() {
    let mut h = Harness::new();
    let config = [("color_name_vermelho", "Trabalho"), ("color_style", "both")];
    h.init_with(&config);
    h.make_note("Alpha", "texto");
    let card = h.menu("Alpha.md", "color:vermelho");
    assert_eq!(chip_labels(&card).last().unwrap(), "Trabalho (1)");
    let menu = item(&card, "Alpha.md").menu;
    let red = menu.iter().find(|e| e.id == "color:vermelho").unwrap();
    assert_eq!(red.label, "Cor: Trabalho");
    assert_eq!(color_style(&card), ColorStyle::Both);
    let detail = h.click("Alpha.md");
    let picker = card_button(&detail, "color:vermelho");
    assert_eq!(picker.label, "Trabalho");
    assert_eq!(card_button(&detail, "color:azul").label, "");

    h.action("back");
    let card = h.init_with(&[("color_style", "fill")]);
    assert_eq!(color_style(&card), ColorStyle::Fill);
    let card = h.init_with(&[("color_style", "nonsense")]);
    assert_eq!(color_style(&card), ColorStyle::Bar);
    assert_eq!(color_style(&h.init()), ColorStyle::Bar);
}

#[test]
fn drop_onto_note_creates_folder_with_both() {
    let mut h = Harness::new();
    h.init();
    notes_with(&mut h, &["A", "B", "C"]);

    let card = h.drop("A.md", "B.md", Onto);
    assert!(common::reorderable(&card), "rows are always draggable");
    assert_eq!(card_button(&card, "sort").label, "Ordem: recentes");
    assert!(!common::headings(&card).is_empty(), "day groups are on");
    assert_eq!(folder_names(&h), ["Nova pasta"]);
    let notice = card.notice.expect("notice");
    assert_eq!(notice.text, "Pasta criada com as duas notas");
    let open = notice.action.expect("action");
    assert_eq!(open.label, "Abrir");
    let notes = &h.files.meta()["notes"];
    assert_eq!(notes["A.md"]["folder"], "f1");
    assert_eq!(notes["B.md"]["folder"], "f1");
    assert!(notes["C.md"]["folder"].is_null());

    let card = h.action(&open.id);
    assert_eq!(ids(&card), ["B.md", "A.md"]);
    assert!(card.notice.is_none());
    assert!(
        common::chips(&card)
            .iter()
            .any(|c| c.id == "chip:folder:f1" && c.active)
    );

    h.action("chip:all");
    let card = h.action("group");
    assert!(common::reorderable(&card), "also without day groups");
    let card = h.drop("C.md", "chip:folder:f1", Onto);
    assert_eq!(chip_labels(&card)[2], "Nova pasta (3)");
}

#[test]
fn drop_folder_name_gets_suffix_on_conflict() {
    let mut h = Harness::new();
    h.init();
    notes_with(&mut h, &["A", "B", "C", "D", "E", "F"]);
    h.drop("A.md", "B.md", Onto);
    h.drop("C.md", "D.md", Onto);
    h.drop("E.md", "F.md", Onto);
    assert_eq!(
        folder_names(&h),
        ["Nova pasta", "Nova pasta 2", "Nova pasta 3"]
    );
}

#[test]
fn delete_and_move_offer_undo() {
    let mut h = Harness::new();
    h.init();
    notes_with(&mut h, &["A", "B", "C"]);
    h.action("folder-new");
    h.submit("new-folder", "Pasta");
    h.action("chip:all");
    h.menu("B.md", "move:f1");
    h.menu("B.md", "color:verde");
    h.menu("B.md", "pin");
    h.drop("B.md", "A.md", Before);
    let before = h.files.meta()["notes"]["B.md"].clone();

    let card = h.menu("B.md", "delete");
    let notice = card.notice.expect("delete notice");
    assert_eq!(notice.action.expect("undo").id, "undo");
    assert!(h.files.exists(".arquivo/B.md") && !h.files.exists("B.md"));
    assert!(
        h.input("search", "").notice.is_none(),
        "only the producing card carries it"
    );

    let card = h.action("undo");
    assert!(h.files.exists("B.md") && !h.files.exists(".arquivo/B.md"));
    assert_eq!(h.files.meta()["notes"]["B.md"], before);
    assert!(ids(&card).contains(&"B.md".to_owned()));
    assert!(card.notice.is_none());
    assert!(
        messages(&h.action("undo")).is_empty(),
        "a used token does nothing"
    );

    let card = h.menu("C.md", "move:f1");
    assert!(card.notice.expect("move notice").text.contains("Pasta"));
    let card = h.action("undo");
    assert!(h.files.meta()["notes"]["C.md"]["folder"].is_null());
    assert!(card.notice.is_none());
    let card = h.menu("C.md", "move:none");
    assert!(card.notice.is_none(), "no change, no notice");
}

#[test]
fn reopens_last_note() {
    let mut h = Harness::new();
    h.init();
    h.make_note("Alpha", "um");
    h.make_note("Bravo", "dois");
    h.click("Bravo.md");
    assert_eq!(h.files.meta()["prefs"]["last"], "Bravo.md");

    let card = h.init();
    assert_eq!(markdown(&card).source, "dois");
    h.submit("title", "Charlie");
    assert_eq!(h.files.meta()["prefs"]["last"], "Charlie.md");
    let card = h.init();
    assert_eq!(markdown(&card).source, "dois");

    let card = h.action("back");
    assert_eq!(ids(&card).len(), 2);
    assert!(h.files.meta()["prefs"]["last"].is_null());
    assert_eq!(ids(&h.init()).len(), 2);

    h.click("Alpha.md");
    h.action("delete");
    assert_eq!(ids(&h.init()), ["Charlie.md"]);

    h.click("Charlie.md");
    h.files.remove("Charlie.md");
    assert!(ids(&h.init()).is_empty());
    assert!(h.files.meta()["prefs"]["last"].is_null());
}

#[test]
fn word_count_line() {
    let mut h = Harness::new();
    h.init();
    let card = h.action("new");
    assert_eq!(texts(&card), ["0 palavras · editada agora"]);
    let card = h.edit("# Título\ndois três");
    assert_eq!(texts(&card), ["3 palavras · editada agora"]);
    assert_eq!(texts(&h.edit("só")), ["1 palavra · editada agora"]);
    h.tick(600);
    let card = h.send(Event::Refresh);
    assert_eq!(texts(&card), ["1 palavra · editada há 10 min"]);
}

fn archive_with(h: &Harness, name: &str, age_days: u64) {
    h.files
        .put_at(&format!(".arquivo/{name}"), "texto", START - age_days * DAY);
}

/// Creates a note at `age_days` before `START` and archives it from the list.
fn archive_aged(h: &mut Harness, title: &str, age_days: u64) {
    h.clock.set(START - age_days * DAY);
    h.make_note(title, "texto");
    h.menu(&format!("{title}.md"), "delete");
    h.clock.set(START);
}

#[test]
fn archive_cleanup_removes_old_items_once_a_day() {
    let mut h = Harness::new();
    h.clock.set(START - 40 * DAY);
    h.init_with(&[("archive_cleanup_days", "30")]);
    archive_aged(&mut h, "Velha", 40);
    archive_aged(&mut h, "Nova", 5);
    assert!(
        h.files.exists(".arquivo/Velha.md"),
        "no cleanup before a refresh"
    );

    let card = h.send(Event::Refresh);
    assert!(!h.files.exists(".arquivo/Velha.md") && h.files.exists(".arquivo/Nova.md"));
    assert_eq!(chip_labels(&card)[2], "Arquivo (1)");

    archive_aged(&mut h, "Outra", 90);
    h.send(Event::Refresh);
    assert!(h.files.exists(".arquivo/Outra.md"), "already cleaned today");

    h.tick(DAY);
    h.send(Event::Refresh);
    assert!(!h.files.exists(".arquivo/Outra.md"));
    assert!(h.files.exists(".arquivo/Nova.md"), "6 days old is kept");
}

#[test]
fn archive_item_without_date_counts_from_first_sight() {
    let mut h = Harness::new();
    archive_with(&h, "Legada.md", 4000);
    h.init_with(&[("archive_cleanup_days", "30")]);
    h.send(Event::Refresh);
    assert!(
        h.files.exists(".arquivo/Legada.md"),
        "the file mtime is not the archive date"
    );
    assert_eq!(
        h.files.meta()["archived"]["Legada.md"]["archived_at"],
        START
    );

    h.tick(29 * DAY);
    h.send(Event::Refresh);
    assert!(h.files.exists(".arquivo/Legada.md"));
    h.tick(2 * DAY);
    h.send(Event::Refresh);
    assert!(!h.files.exists(".arquivo/Legada.md"));
}

#[test]
fn archive_cleanup_zero_days_never_cleans() {
    let mut h = Harness::new();
    archive_with(&h, "Velha.md", 4000);
    h.init();
    h.send(Event::Refresh);
    h.tick(DAY);
    h.send(Event::Refresh);
    assert!(h.files.exists(".arquivo/Velha.md"));
}

#[test]
fn empty_note_delete_policy() {
    let mut h = Harness::new();
    h.init();
    h.action("new");
    h.edit("  \n ");
    let card = h.action("delete");
    assert!(!h.files.exists("Sem título.md") && !h.files.exists(".arquivo/Sem título.md"));
    assert!(card.notice.is_none() && messages(&card).is_empty());

    h.init_with(&[("delete_empty", "false")]);
    h.action("new");
    let card = h.action("delete");
    assert!(!h.files.exists("Sem título.md") && h.files.exists(".arquivo/Sem título.md"));
    assert!(card.notice.is_some());
}

#[test]
fn open_formatted_option() {
    let mut h = Harness::new();
    h.files.put("Cheia.md", "texto");
    h.files.put("Vazia.md", "");
    h.init_with(&[("open_formatted", "true")]);
    assert!(!markdown(&h.click("Cheia.md")).editable);
    h.action("back");
    assert!(markdown(&h.click("Vazia.md")).editable);
    h.action("back");
    h.init_with(&[("open_formatted", "false")]);
    assert!(markdown(&h.click("Cheia.md")).editable);
}

#[test]
fn ctrl_f_focuses_search_once() {
    let mut h = Harness::new();
    h.files.put("A.md", "a");
    let card = h.init();
    let keys: Vec<_> = card
        .shortcuts
        .iter()
        .map(|s| (&*s.keys, &*s.action))
        .collect();
    assert!(keys.contains(&("ctrl+f", "focus-search")));
    assert!(keys.contains(&("ctrl+r", "refresh")));
    assert!(
        input(&card, "search").unwrap().autofocus,
        "first appearance"
    );
    assert!(!input(&h.input("search", "a"), "search").unwrap().autofocus);

    let card = h.action("focus-search");
    assert!(input(&card, "search").unwrap().autofocus);
    let card = h.input("search", "ab");
    assert!(!input(&card, "search").unwrap().autofocus);

    h.files.put("B.md", "ab");
    h.input("search", "");
    assert_eq!(items(&h.action("refresh")).len(), 2);
}
