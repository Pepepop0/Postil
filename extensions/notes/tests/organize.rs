mod common;

use common::{
    Harness, card_button, chip_labels, chips, headings, ids, input, item, markdown, texts,
};
use postil_sdk::DropPosition::{After, Before, Onto};

#[test]
fn folders_create_rename_delete() {
    let mut h = Harness::new();
    h.init();
    let card = h.action("folder-new");
    assert!(input(&card, "new-folder").is_some());
    let card = h.input("new-folder", "Trab");
    assert_eq!(input(&card, "new-folder").unwrap().value, "Trab");

    let card = h.submit("new-folder", "Trabalho");
    assert!(input(&card, "new-folder").is_none());
    assert_eq!(
        chip_labels(&card),
        [
            "Todas (0)",
            "Sem pasta (0)",
            "Trabalho (0)",
            "Arquivo (0)",
            "+ Pasta"
        ]
    );
    assert!(chips(&card)[2].active && chips(&card)[2].drop_target);

    h.action("folder-new");
    assert_eq!(chip_labels(&h.submit("new-folder", "  ")).len(), 5);

    h.action("new");
    let card = h.action("back");
    assert_eq!(chip_labels(&card)[2], "Trabalho (1)");

    let card = h.action("folder-rename");
    assert_eq!(input(&card, "rename-folder").unwrap().value, "Trabalho");
    let card = h.submit("rename-folder", "Casa");
    assert_eq!(chip_labels(&card)[2], "Casa (1)");
    assert_eq!(h.files.meta()["folders"][0]["name"], "Casa");

    let card = h.action("folder-delete");
    assert_eq!(
        chip_labels(&card),
        ["Todas (1)", "Sem pasta (1)", "Arquivo (0)", "+ Pasta"]
    );
    assert_eq!(ids(&card), ["Sem título.md"]);
    assert!(h.files.meta()["notes"]["Sem título.md"]["folder"].is_null());
}

#[test]
fn dropped_moves_between_folders_and_reorders() {
    let mut h = Harness::new();
    h.init();
    for title in ["A", "B", "C"] {
        h.tick(100);
        h.make_note(title, title);
    }
    h.action("folder-new");
    h.submit("new-folder", "Pasta");
    h.action("chip:all");

    let card = h.drop("A.md", "chip:folder:f1", Onto);
    assert_eq!(chip_labels(&card)[1..3], ["Sem pasta (2)", "Pasta (1)"]);
    let card = h.action("chip:folder:f1");
    assert_eq!(ids(&card), ["A.md"]);
    assert!(
        item(&card, "A.md")
            .menu
            .iter()
            .any(|e| e.id == "move:f1" && e.active)
    );
    let card = h.drop("A.md", "chip:none", Onto);
    assert_eq!(chip_labels(&card)[1], "Sem pasta (3)");
    h.action("chip:all");

    let card = h.drop("A.md", "C.md", Before);
    assert_eq!(card_button(&card, "sort").label, "Ordem: manual");
    assert!(common::reorderable(&card));
    assert_eq!(ids(&card), ["A.md", "C.md", "B.md"]);
    let card = h.drop("A.md", "B.md", After);
    assert_eq!(ids(&card), ["C.md", "B.md", "A.md"]);
    let notes = &h.files.meta()["notes"];
    assert_eq!(notes["C.md"]["order"], 0);
    assert_eq!(notes["A.md"]["order"], 2);

    let card = h.drop("B.md", "chip:archive", Onto);
    assert!(h.files.exists(".arquivo/B.md") && !h.files.exists("B.md"));
    assert_eq!(ids(&card), ["C.md", "A.md"]);
    assert_eq!(chip_labels(&card)[3], "Arquivo (1)");
}

#[test]
fn delete_archives_nonempty_and_restore_works() {
    let mut h = Harness::new();
    h.init();
    h.make_note("Plano", "texto");
    h.menu("Plano.md", "color:verde");
    h.menu("Plano.md", "pin");

    let card = h.menu("Plano.md", "delete");
    assert!(ids(&card).is_empty());
    assert!(h.files.exists(".arquivo/Plano.md") && !h.files.exists("Plano.md"));
    assert_eq!(chip_labels(&card)[2], "Arquivo (1)");
    let meta = h.files.meta();
    assert_eq!(meta["archived"]["Plano.md"]["color"], "verde");
    assert!(meta["notes"]["Plano.md"].is_null());

    let card = h.action("chip:archive");
    assert_eq!(ids(&card), ["Plano.md"]);
    let card = h.click("Plano.md");
    assert_eq!(markdown(&card).source, "texto");
    assert!(!markdown(&card).editable);

    h.action("back");
    h.make_note("Plano", "outro");
    h.action("chip:archive");
    h.click("Plano.md");
    let card = h.action("restore");
    assert!(ids(&card).is_empty());
    let card = h.action("back");
    assert_eq!(ids(&card).len(), 2);
    let restored = item(&card, "Plano (2).md");
    assert_eq!(restored.color.as_deref(), Some("verde"));
    assert!(restored.pinned);
    assert!(h.files.exists("Plano (2).md") && !h.files.exists(".arquivo/Plano.md"));
}

#[test]
fn empty_archive_and_delete_forever() {
    let mut h = Harness::new();
    h.init();
    for _ in 0..3 {
        h.make_note("N", "t");
        h.menu("N.md", "delete");
    }
    assert_eq!(h.files.names(".arquivo"), ["N (2).md", "N (3).md", "N.md"]);

    assert_eq!(ids(&h.action("chip:archive")).len(), 3);
    let card = h.menu("N (2).md", "delete-forever");
    assert_eq!(ids(&card).len(), 2);
    assert!(!h.files.exists(".arquivo/N (2).md"));
    h.click("N.md");
    assert_eq!(ids(&h.action("delete-forever")).len(), 1);

    let card = h.action("empty-archive");
    assert!(ids(&card).is_empty());
    assert_eq!(texts(&card), ["O arquivo está vazio."]);
    assert!(h.files.names(".arquivo").is_empty());
    let card = h.action("back");
    assert_eq!(chip_labels(&card)[2], "Arquivo (0)");
}

#[test]
fn groups_by_day() {
    const LOCAL_MIDNIGHT: u64 = 1_728_010_800;
    let now = LOCAL_MIDNIGHT + 12 * 3600;
    let mut h = Harness::new();
    h.clock.set(now);
    h.files.put_at("Hoje.md", "a", LOCAL_MIDNIGHT + 60);
    h.files.put_at("Ontem.md", "b", LOCAL_MIDNIGHT - 60);
    h.files.put_at("Antes.md", "c", now - 3 * 86_400);

    let card = h.init_with(&[("host.utc_offset_secs", "0")]);
    assert_eq!(headings(&card), ["Hoje", "1 out"]);

    let card = h.init_with(&[("host.utc_offset_secs", "-10800")]);
    assert_eq!(headings(&card), ["Hoje", "Ontem", "1 out"]);
    assert_eq!(ids(&card), ["Hoje.md", "Ontem.md", "Antes.md"]);
    let metas: Vec<_> = ids(&card)
        .iter()
        .map(|id| item(&card, id).meta.unwrap())
        .collect();
    assert_eq!(metas, ["há 11 h", "ontem", "1 out"]);

    let card = h.menu("Ontem.md", "pin");
    assert_eq!(headings(&card), ["Fixadas", "Hoje", "1 out"]);
    let card = h.action("group");
    assert!(headings(&card).is_empty());
    assert!(!card_button(&card, "group").active);
}
