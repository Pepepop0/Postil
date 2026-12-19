mod common;

use common::{Harness, card_button_ids, headings, items, last_text, markdown};
use postil_sdk::{Component, Event};

#[test]
fn clicking_an_issue_opens_the_detail_and_back_returns() {
    let mut h = Harness::new();
    h.init();
    let card = h.click("DEMO-1");
    let urls = h.fake.requests.borrow().clone();
    assert!(urls[urls.len() - 3].contains("/rest/api/3/issue/DEMO-1?fields=summary,status"));
    assert!(urls[urls.len() - 2].ends_with("/issue/DEMO-1/comment?maxResults=10&orderBy=-created"));
    assert!(urls[urls.len() - 1].ends_with("/issue/DEMO-1/worklog?maxResults=50"));

    assert_eq!(
        headings(&card),
        ["DEMO-1 Fix the login page", "Apontar horas"]
    );
    let link = &items(&card, 0)[0];
    assert_eq!(link.title, "Abrir DEMO-1 no navegador");
    assert_eq!(
        link.url.as_deref(),
        Some("https://demo.example.net/browse/DEMO-1")
    );
    assert_eq!(card_button_ids(&card), ["back", "refresh"]);
    assert_eq!(card.shortcuts.len(), 1);
    assert_eq!(
        (
            card.shortcuts[0].keys.as_str(),
            card.shortcuts[0].action.as_str()
        ),
        ("escape", "back")
    );
    let Component::Markdown(doc) = &card.body[2] else {
        panic!("markdown after the link");
    };
    assert!(!doc.editable && !doc.images);

    let card = h.action("back");
    assert_eq!(items(&card, 0).len(), 3);
}

#[test]
fn detail_converts_adf_comments_and_worklogs() {
    let mut h = Harness::new();
    h.init();
    let source = markdown(&h.click("DEMO-1"));
    assert!(source.contains("- **Status:** In Progress"));
    assert!(source.contains("- **Etiquetas:** frontend, auth"));
    assert!(source.contains("- **Responsável:** Demo Me"));
    assert!(source.contains("## Descrição\n\n## Problem\n\nUsers **cannot** log in via [SSO](https://sso.example.net)  \n@Demo Boss https://demo.example.net/browse/DEMO-2"));
    assert!(source.contains("- first\n- second\n\n1. one"));
    assert!(source.contains("```rust\nlet x = 1;\n```"));
    assert!(source.contains("> quoted\n\n---\n\n[unsupported content]"));
    assert!(source.contains("## Comentários\n\n**Demo Boss** · há 1 h\n\nPlease prioritize."));
    assert!(source.contains("**Demo Me** · ontem\n\nOn it."));
    assert!(source.contains("## Horas lançadas\n\n- Demo Me · 1h 30m · 3 nov\n- Demo Boss · 1h · 3 nov\n- Demo Me · 30m · 30 out\n\n**Total:** 3h"));
}

#[test]
fn detail_shows_time_tracking_and_parent() {
    let mut h = Harness::new();
    h.init();
    let source = markdown(&h.click("DEMO-1"));
    assert!(source.contains("- **Projeto:** Demo Project (DEMO)"));
    assert!(source.contains("- **Pai:** DEMO-100 Login epic"));
    assert!(source.contains("- **Tempo gasto:** 1h 30m"));
    assert!(source.contains("- **Estimativa original:** 8h"));
    assert!(source.contains("- **Restante:** 6h 30m"));

    let plain = r#"{"key":"DEMO-1","fields":{"summary":"S","description":"plain text"}}"#;
    h.route("/issue/DEMO-1?", 200, plain);
    let source = markdown(&h.action("refresh"));
    assert!(!source.contains("Pai"));
    assert!(!source.contains("Tempo gasto"));
    assert!(source.contains("## Descrição\n\nplain text"));
}

#[test]
fn failed_detail_request_names_the_request_and_stays_on_the_list() {
    let mut h = Harness::new();
    h.init();
    h.route("/issue/DEMO-1?", 404, "{}");
    let card = h.click("DEMO-1");
    assert_eq!(items(&card, 0).len(), 3);
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Erro: issue DEMO-1: 404: not found")
    );

    h.file("/issue/DEMO-1?", "issue.json");
    h.route("/comment", 500, "{}");
    let card = h.click("DEMO-1");
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Erro: comments DEMO-1: 500: unexpected response from Jira")
    );

    h.click("../../etc");
    let card = h.send(Event::ItemClicked("not a key".into()));
    assert!(
        last_text(&card)
            .unwrap()
            .starts_with("Erro: invalid issue key")
    );
}

#[test]
fn failed_detail_refresh_keeps_the_content_with_an_error_line() {
    let mut h = Harness::new();
    h.init();
    let good = h.click("DEMO-1");
    h.route("/worklog", 429, "{}");
    let card = h.action("refresh");
    assert_eq!(markdown(&card), markdown(&good));
    assert_eq!(card.body.len(), good.body.len() + 1);
    assert_eq!(
        last_text(&card).as_deref(),
        Some("Erro: worklog DEMO-1: 429: rate limited, try again later")
    );
}
