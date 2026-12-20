mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::{Harness, START, card_button, ids, input, item, markdown, texts};
use postil_host::ports::{HttpRequest, HttpResponse, Notifier, SecretStore, Transport, UrlOpener};
use postil_host::testing::install_extension;
use postil_host::{Component, Event as HostEvent, Host, Instance, Limits, Ports};
use postil_sdk::Event;
use url::Url;

#[test]
fn creates_renames_and_deletes_notes() {
    let mut h = Harness::new();
    let card = h.init();
    assert_eq!(card.title, "Notas");
    assert!(ids(&card).is_empty());

    let card = h.action("new");
    assert_eq!(h.files.text("Sem título.md"), Some(String::new()));
    assert!(markdown(&card).editable);
    assert_eq!(input(&card, "title").unwrap().value, "Sem título");

    h.edit("# Oi\ntexto");
    assert_eq!(
        h.files.text("Sem título.md").as_deref(),
        Some("# Oi\ntexto")
    );
    h.submit("title", "Ideias: hoje");
    assert!(!h.files.exists("Sem título.md"));
    assert_eq!(
        h.files.text("Ideias- hoje.md").as_deref(),
        Some("# Oi\ntexto")
    );

    let card = h.action("back");
    let row = item(&card, "Ideias- hoje.md");
    assert_eq!(row.title, "Ideias- hoje");
    assert_eq!(row.subtitle.as_deref(), Some("Oi"));
    assert_eq!(row.meta.as_deref(), Some("agora"));

    let card = h.menu("Ideias- hoje.md", "delete");
    assert!(ids(&card).is_empty());
    assert_eq!(h.files.names(".arquivo"), ["Ideias- hoje.md"]);

    h.action("new");
    h.edit("  \n ");
    h.action("delete");
    assert!(!h.files.exists("Sem título.md"));
    assert_eq!(h.files.names(".arquivo"), ["Ideias- hoje.md"]);
}

#[test]
fn search_ignores_case_and_accents_and_reads_bodies() {
    let mut h = Harness::new();
    h.files.put("Reunião.md", "Pauta do ÔNIBUS");
    h.files.put("Receitas.md", "bolo de cenoura");
    let card = h.init();
    assert_eq!(ids(&card).len(), 2);
    assert!(input(&card, "search").unwrap().autofocus);

    assert_eq!(ids(&h.input("search", "REUNIAO")), ["Reunião.md"]);
    assert_eq!(ids(&h.input("search", "onibus")), ["Reunião.md"]);
    assert_eq!(ids(&h.input("search", "CENOURA bolo")), ["Receitas.md"]);
    let card = h.input("search", "zzz");
    assert!(ids(&card).is_empty());
    assert_eq!(texts(&card), ["Nada encontrado."]);
    assert_eq!(ids(&h.action("escape")).len(), 2);
}

#[test]
fn pins_colors_and_sorts() {
    let mut h = Harness::new();
    h.init();
    for title in ["Alpha", "Bravo", "Charlie"] {
        h.tick(100);
        h.make_note(title, "texto");
    }
    h.tick(100);
    h.click("Alpha.md");
    h.edit("mudou");
    let card = h.action("back");
    assert_eq!(ids(&card), ["Alpha.md", "Charlie.md", "Bravo.md"]);

    let card = h.menu("Bravo.md", "pin");
    assert_eq!(ids(&card), ["Bravo.md", "Alpha.md", "Charlie.md"]);
    let bravo = item(&card, "Bravo.md");
    assert!(bravo.pinned);
    assert!(bravo.menu.iter().any(|entry| entry.label == "Desafixar"));

    let card = h.menu("Bravo.md", "color:azul");
    assert_eq!(item(&card, "Bravo.md").color.as_deref(), Some("azul"));
    let menu = item(&card, "Bravo.md").menu;
    assert!(menu.iter().any(|e| e.id == "color:azul" && e.active));
    assert_eq!(
        menu.iter().filter(|e| e.id.starts_with("color:")).count(),
        9
    );

    let card = h.action("sort");
    assert_eq!(card_button(&card, "sort").label, "Ordem: nome");
    assert_eq!(ids(&card), ["Bravo.md", "Alpha.md", "Charlie.md"]);
    let card = h.action("sort");
    assert_eq!(card_button(&card, "sort").label, "Ordem: criação");
    assert_eq!(ids(&card), ["Bravo.md", "Charlie.md", "Alpha.md"]);
    let card = h.action("sort");
    assert_eq!(card_button(&card, "sort").label, "Ordem: manual");
    assert!(common::reorderable(&card));

    let meta = h.files.meta();
    assert_eq!(meta["sort"], "manual");
    assert_eq!(meta["notes"]["Bravo.md"]["pinned"], true);
    assert_eq!(meta["notes"]["Bravo.md"]["color"], "azul");
}

#[test]
fn list_detail_navigation() {
    let mut h = Harness::new();
    h.init();
    for title in ["A", "B", "C"] {
        h.tick(100);
        h.make_note(title, title);
    }
    let card = h.click("B.md");
    assert_eq!(markdown(&card).source, "B");
    assert!(markdown(&card).editable);
    let keys: Vec<_> = card
        .shortcuts
        .iter()
        .map(|s| (&*s.keys, &*s.action))
        .collect();
    assert!(keys.contains(&("alt+down", "next")));

    let card = h.action("toggle-edit");
    assert!(!markdown(&card).editable);
    assert_eq!(card_button(&card, "toggle-edit").label, "Editar");

    let card = h.action("next");
    assert_eq!(input(&card, "title").unwrap().value, "A");
    let card = h.action("previous");
    assert_eq!(input(&card, "title").unwrap().value, "B");
    let card = h.action("previous");
    assert_eq!(input(&card, "title").unwrap().value, "C");
    let card = h.action("previous");
    assert_eq!(input(&card, "title").unwrap().value, "C");

    let card = h.action("back");
    assert!(item(&card, "C.md").selected);
    h.action("select-down");
    let card = h.action("open-selected");
    assert_eq!(input(&card, "title").unwrap().value, "B");
    h.action("back");

    h.init_with(&[("open_formatted", "true")]);
    assert!(!markdown(&h.click("B.md")).editable);
}

#[test]
fn title_collision_gets_suffix() {
    let mut h = Harness::new();
    h.init();
    h.action("new");
    h.action("back");
    h.action("new");
    assert!(h.files.exists("Sem título.md") && h.files.exists("Sem título (2).md"));
    let card = h.submit("title", "Sem título");
    assert_eq!(input(&card, "title").unwrap().value, "Sem título (2)");
    h.action("back");

    h.make_note("Foo", "x");
    h.click("Sem título (2).md");
    let card = h.submit("title", "Foo");
    assert_eq!(input(&card, "title").unwrap().value, "Foo (2)");
    assert!(h.files.exists("Foo (2).md") && h.files.exists("Foo.md"));

    h.submit("title", "a/b:c");
    assert!(h.files.exists("a-b-c.md"));
    h.submit("title", &"x".repeat(150));
    assert!(h.files.exists(&format!("{}.md", "x".repeat(100))));
}

#[test]
fn external_files_appear_on_refresh() {
    let mut h = Harness::new();
    h.files.put_at("A.md", "antigo", START - 100);
    h.files.put_at("B.md", "outro", START - 100);
    h.init();
    h.files.clear_reads();
    let card = h.send(Event::Refresh);
    assert!(h.files.reads().is_empty());
    assert_eq!(ids(&card).len(), 2);

    h.files.put("C.md", "novo");
    h.files.put("A.md", "alterado");
    h.files.put(".oculto.md", "x");
    h.files.remove("B.md");
    let card = h.send(Event::Refresh);
    assert_eq!(h.files.reads(), ["A.md", "C.md"]);
    let listed = ids(&card);
    assert_eq!(listed.len(), 2);
    assert!(listed.contains(&"C.md".to_owned()));
    assert_eq!(item(&card, "A.md").subtitle.as_deref(), Some("alterado"));
}

#[test]
fn refresh_does_not_reload_open_note() {
    let mut h = Harness::new();
    h.files.put_at("A.md", "v0", START - 100);
    h.init();
    h.click("A.md");
    h.edit("v1");
    h.tick(10);
    h.files.put("A.md", "externo");
    h.files.clear_reads();
    let card = h.send(Event::Refresh);
    assert_eq!(markdown(&card).source, "v1");
    assert!(h.files.reads().is_empty());

    h.action("back");
    let card = h.send(Event::Refresh);
    assert_eq!(item(&card, "A.md").subtitle.as_deref(), Some("externo"));
    assert_eq!(markdown(&h.click("A.md")).source, "externo");
}

struct NoNetwork;

impl Transport for NoNetwork {
    fn get(&self, _request: HttpRequest) -> Result<HttpResponse, String> {
        Err("no network in notes tests".to_owned())
    }

    fn post(&self, _request: HttpRequest, _body: Vec<u8>) -> Result<HttpResponse, String> {
        Err("no network in notes tests".to_owned())
    }
}

impl Notifier for NoNetwork {
    fn notify(&self, _title: &str, _body: &str) -> Result<(), String> {
        Ok(())
    }
}

impl SecretStore for NoNetwork {
    fn get(&self, _extension: &str, _name: &str) -> Result<String, String> {
        Err("no secrets in notes tests".to_owned())
    }

    fn set(&self, _extension: &str, _name: &str, _value: &str) -> Result<(), String> {
        Ok(())
    }

    fn delete(&self, _extension: &str, _name: &str) -> Result<(), String> {
        Ok(())
    }

    fn exists(&self, _extension: &str, _name: &str) -> Result<bool, String> {
        Ok(false)
    }
}

impl UrlOpener for NoNetwork {
    fn open(&self, _url: &Url) -> Result<(), String> {
        Ok(())
    }
}

fn session(root: &Path) -> Instance {
    let fake = Arc::new(NoNetwork);
    let ports = Ports {
        transport: fake.clone(),
        secrets: fake.clone(),
        opener: fake.clone(),
        notifier: fake,
    };
    let limits = Limits {
        call_timeout: Duration::from_secs(5),
    };
    let host = Host::new(ports, root.join("data"), limits).unwrap();
    let extension = host.load(&root.join("extensions/notes")).unwrap();
    let mut instance = extension.instantiate().unwrap();
    instance.update(extension.init_event()).unwrap();
    instance
}

fn host_source(card: &postil_host::Card) -> String {
    let doc = card.body.iter().find_map(|component| match component {
        Component::Markdown(doc) => Some(doc),
        _ => None,
    });
    doc.expect("markdown component").source.clone()
}

#[test]
fn edits_persist_across_restart() {
    let dir = tempfile::tempdir().unwrap();
    let notes_dir = dir.path().join("notas");
    let config = format!("notes_dir = {:?}\n", notes_dir.to_str().unwrap());
    install_extension(&dir.path().join("extensions"), "notes", &config);

    let mut first = session(dir.path());
    first.update(HostEvent::Action("new".into())).unwrap();
    first
        .update(HostEvent::TextChanged("# hello\nworld".into()))
        .unwrap();
    drop(first);
    let saved = std::fs::read_to_string(notes_dir.join("Sem título.md")).unwrap();
    assert_eq!(saved, "# hello\nworld");

    let mut second = session(dir.path());
    let card = second
        .update(HostEvent::ItemClicked("Sem título.md".into()))
        .unwrap();
    assert_eq!(host_source(&card), "# hello\nworld");
}
