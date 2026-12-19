mod common;

use std::time::{Duration, Instant};

use common::{Harness, META, START, ids, markdown, messages, texts};
use postil_sdk::{Asset, Event};

#[test]
fn failed_metadata_write_keeps_note() {
    let mut h = Harness::new();
    h.init();
    h.files.fail_writes_to(META);

    let card = h.action("new");
    assert!(h.files.exists("Sem título.md"));
    let expected = "Erro: Metadados não gravados: cannot write '.postil-notes.json'";
    assert_eq!(messages(&card), [expected]);

    h.edit("salvo");
    assert_eq!(h.files.text("Sem título.md").as_deref(), Some("salvo"));
    assert_eq!(messages(&h.action("back")), [expected]);

    h.files.stop_failing();
    let card = h.menu("Sem título.md", "pin");
    assert!(messages(&card).is_empty());
    assert_eq!(h.files.meta()["notes"]["Sem título.md"]["pinned"], true);
}

#[test]
fn corrupt_metadata_is_backed_up() {
    let mut h = Harness::new();
    h.files.put(META, "{ nope");
    h.files.put("A.md", "a");

    let card = h.init();
    assert_eq!(
        h.files.text(".postil-notes.json.bak").as_deref(),
        Some("{ nope")
    );
    assert!(!h.files.exists(META));
    assert!(texts(&card).iter().any(|text| text.starts_with("Aviso:")));
    assert_eq!(ids(&card), ["A.md"]);

    h.menu("A.md", "pin");
    assert_eq!(h.files.meta()["notes"]["A.md"]["pinned"], true);
}

#[test]
fn lists_500_notes_within_budget() {
    let mut h = Harness::new();
    for i in 0..500u64 {
        let body = format!("# Título {i}\n{}", "linha de texto ".repeat(40));
        h.files.put_at(&format!("Nota {i:03}.md"), &body, START - i);
    }
    let begin = Instant::now();
    let card = h.init();
    assert!(
        begin.elapsed() < Duration::from_secs(1),
        "init took {:?}",
        begin.elapsed()
    );
    assert_eq!(ids(&card).len(), 500);

    let begin = Instant::now();
    h.send(Event::Refresh);
    let card = h.input("search", "texto");
    assert!(
        begin.elapsed() < Duration::from_secs(1),
        "refresh and search took {:?}",
        begin.elapsed()
    );
    assert_eq!(ids(&card).len(), 500);
}

#[test]
fn asset_pasted_is_stored_under_attachments() {
    let mut h = Harness::new();
    h.init();
    h.make_note("Foto", "x");
    let before = h.click("Foto.md");

    let paste = |path: &str| {
        Event::AssetPasted(Asset {
            path: path.to_owned(),
            data: vec![1, 2, 3],
        })
    };
    let after = h.send(paste("anexos/img-1-0.png"));
    assert_eq!(h.files.bytes("anexos/img-1-0.png"), Some(vec![1, 2, 3]));
    assert_eq!(markdown(&after).source, markdown(&before).source);
    assert_eq!(markdown(&after).editable, markdown(&before).editable);
    assert!(messages(&after).is_empty());

    let card = h.send(paste("elsewhere/img.png"));
    assert!(messages(&card)[0].starts_with("Erro:"));
    assert!(!h.files.exists("elsewhere/img.png"));

    let card = h.action("back");
    assert_eq!(ids(&card), ["Foto.md"]);
}
