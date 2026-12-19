mod common;

use common::{Harness, ids, input, item, markdown, messages};
use postil_sdk::{Card, Component};

fn kinds(card: &Card) -> Vec<&'static str> {
    let kind = |component: &Component| match component {
        Component::Input(_) => "input",
        Component::Markdown(_) => "markdown",
        Component::Text(_) => "text",
        Component::Items(_) => "items",
        Component::Buttons(_) => "buttons",
        Component::Heading(_) => "heading",
        _ => "other",
    };
    card.body.iter().map(kind).collect()
}

#[test]
fn new_note_never_overwrites_an_external_file() {
    let mut h = Harness::new();
    h.init();
    h.files.put("Sem título.md", "externo");

    h.action("new");
    assert_eq!(h.files.text("Sem título.md").as_deref(), Some("externo"));
    assert_eq!(h.files.text("Sem título (2).md").as_deref(), Some(""));
}

#[test]
fn rename_and_restore_avoid_external_files() {
    let mut h = Harness::new();
    h.init();
    h.make_note("Plano", "texto");
    h.make_note("Outro", "x");
    h.files.put("Alvo.md", "externo");
    h.click("Outro.md");
    h.submit("title", "Alvo");
    assert_eq!(h.files.text("Alvo.md").as_deref(), Some("externo"));
    assert_eq!(h.files.text("Alvo (2).md").as_deref(), Some("x"));
    h.action("back");

    h.menu("Plano.md", "delete");
    h.files.put("Plano.md", "chegou depois");
    h.action("chip:archive");
    h.click("Plano.md");
    h.action("restore");
    h.action("back");
    assert_eq!(h.files.text("Plano.md").as_deref(), Some("chegou depois"));
    assert_eq!(h.files.text("Plano (2).md").as_deref(), Some("texto"));

    h.make_note("Novo", "y");
    h.files.put(".arquivo/Novo.md", "ja arquivada");
    h.menu("Novo.md", "delete");
    assert_eq!(
        h.files.text(".arquivo/Novo.md").as_deref(),
        Some("ja arquivada")
    );
    assert_eq!(h.files.text(".arquivo/Novo (2).md").as_deref(), Some("y"));
}

#[test]
fn detail_layout_is_stable_with_an_error_notice() {
    let mut h = Harness::new();
    h.init();
    let created = h.action("new");
    assert!(input(&created, "title").unwrap().autofocus);
    let plain = h.edit("texto");
    assert!(!input(&plain, "title").unwrap().autofocus);
    assert_eq!(kinds(&plain), ["input", "markdown", "text"]);

    h.files.fail_writes_to(common::META);
    let failing = h.action("pin");
    assert!(messages(&failing)[0].starts_with("Erro:"));
    assert_eq!(kinds(&failing), ["input", "markdown", "text", "text"]);
    assert_eq!(markdown(&failing).source, "texto");
}

#[test]
fn list_messages_come_after_the_content() {
    let mut h = Harness::new();
    h.files.put(common::META, "{ nope");
    let card = h.init();
    let kinds = kinds(&card);
    assert_eq!(kinds.first(), Some(&"input"));
    assert_eq!(kinds.last(), Some(&"text"));
}

#[test]
fn title_is_renamed_on_submit_not_while_typing() {
    let mut h = Harness::new();
    h.init();
    h.action("new");
    h.edit("corpo");
    let meta_before = h.files.text(common::META);

    for draft in ["N", "No", "Nov", "Nova"] {
        let card = h.input("title", draft);
        assert_eq!(input(&card, "title").unwrap().value, draft);
    }
    assert!(h.files.exists("Sem título.md") && !h.files.exists("Nova.md"));
    assert_eq!(h.files.text(common::META), meta_before);

    let card = h.submit("title", "Nova");
    assert!(h.files.exists("Nova.md") && !h.files.exists("Sem título.md"));
    assert_eq!(input(&card, "title").unwrap().value, "Nova");
    assert_eq!(h.files.text("Nova.md").as_deref(), Some("corpo"));
}

#[test]
fn pending_title_is_applied_when_leaving_the_note() {
    let mut h = Harness::new();
    h.init();
    h.make_note("A", "a");
    h.tick(100);
    h.make_note("B", "b");

    h.click("A.md");
    h.input("title", "Alfa");
    assert!(h.files.exists("A.md"));
    let card = h.action("back");
    assert_eq!(ids(&card), ["B.md", "Alfa.md"]);
    assert_eq!(item(&card, "Alfa.md").title, "Alfa");

    h.click("Alfa.md");
    h.input("title", "Beta");
    let card = h.action("previous");
    assert!(h.files.exists("Beta.md") && !h.files.exists("Alfa.md"));
    assert_eq!(input(&card, "title").unwrap().value, "B");

    h.input("title", "Gama");
    h.action("next");
    assert!(h.files.exists("Gama.md") && !h.files.exists("B.md"));

    h.click("Beta.md");
    h.input("title", "Fim");
    h.action("delete");
    assert!(h.files.exists(".arquivo/Fim.md") && !h.files.exists("Beta.md"));
}

#[test]
fn blank_title_draft_is_not_applied_when_leaving() {
    let mut h = Harness::new();
    h.init();
    h.make_note("Keep", "k");
    h.click("Keep.md");
    h.input("title", "  ");
    h.action("back");
    assert!(h.files.exists("Keep.md"));
}
