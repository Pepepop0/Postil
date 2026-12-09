mod common;

use common::{Harness, active, chips, field, ids, labels, metric};
use postil_sdk::Event;

fn encoded(url: &str) -> String {
    url.split("jql=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_owned()
}

const CASES: [(&str, &str, &str); 6] = [
    (
        "filter-sprint",
        "assignee = currentUser() AND sprint in openSprints() ORDER BY updated DESC",
        "Abertas",
    ),
    (
        "filter-doing",
        "assignee = currentUser() AND statusCategory = \"In Progress\" ORDER BY updated DESC",
        "Abertas",
    ),
    (
        "filter-recent",
        "assignee = currentUser() AND updated >= -7d ORDER BY updated DESC",
        "Resultados",
    ),
    (
        "filter-created",
        "reporter = currentUser() ORDER BY created DESC",
        "Resultados",
    ),
    (
        "filter-watching",
        "watcher = currentUser() ORDER BY updated DESC",
        "Resultados",
    ),
    (
        "filter-done",
        "assignee = currentUser() AND statusCategory = Done ORDER BY updated DESC",
        "Resultados",
    ),
];

#[test]
fn filter_chips_send_their_jql_constants() {
    let mut h = Harness::new();
    let card = h.init();
    assert_eq!(
        labels(&chips(&card)),
        [
            "Minhas abertas",
            "Minha sprint",
            "Em andamento",
            "Atualizadas",
            "Criadas por mim",
            "Observando",
            "Concluídas",
            "Apontei",
            "Recentes",
            "Horas"
        ]
    );
    for (id, jql, label) in CASES {
        let card = h.action(id);
        assert_eq!(decode(&encoded(&h.last_url())), jql, "{id}");
        assert_eq!(metric(&card).label, label, "{id}");
        assert_eq!(
            active(&chips(&card)),
            [labels(&chips(&card))[index_of(id)].clone()]
        );
    }
}

fn index_of(id: &str) -> usize {
    [
        "filter-open",
        "filter-sprint",
        "filter-doing",
        "filter-recent",
        "filter-created",
        "filter-watching",
        "filter-done",
    ]
    .iter()
    .position(|candidate| *candidate == id)
    .unwrap()
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(&text[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

#[test]
fn adds_apontei_and_recentes_chips() {
    let mut h = Harness::new();
    h.init();
    let card = h.action("filter-logged");
    assert_eq!(
        decode(&encoded(&h.last_url())),
        "worklogAuthor = currentUser() AND worklogDate >= startOfWeek() ORDER BY updated DESC"
    );
    assert_eq!(active(&chips(&card)), ["Apontei"]);
    let card = h.action("filter-viewed");
    assert_eq!(
        decode(&encoded(&h.last_url())),
        "issuekey in issueHistory() ORDER BY lastViewed DESC"
    );
    assert_eq!(active(&chips(&card)), ["Recentes"]);
}

#[test]
fn custom_filters_from_config_become_chips() {
    let table: toml::Table = "[filters]\n\"Zeta bugs\" = \"type = Bug ORDER BY priority DESC\"\n\"Alfa urgentes\" = \"labels = urgent\"\n"
        .parse()
        .unwrap();
    let raw = table["filters"].to_string();
    let mut h = Harness::new();
    let card = h.init_with(&[("filters", &raw)]);
    let names = labels(&chips(&card));
    assert_eq!(&names[9..], ["Alfa urgentes", "Zeta bugs", "Horas"]);

    let card = h.action("filter-custom-1");
    assert_eq!(
        decode(&encoded(&h.last_url())),
        "type = Bug ORDER BY priority DESC"
    );
    assert_eq!(active(&chips(&card)), ["Zeta bugs"]);

    h.submit("login");
    assert_eq!(
        decode(&encoded(&h.last_url())),
        "(type = Bug) AND text ~ \"login\" ORDER BY priority DESC"
    );
    h.action("filter-custom-0");
    assert_eq!(
        decode(&encoded(&h.last_url())),
        "(labels = urgent) AND text ~ \"login\""
    );
    assert!(!h.last_url().contains(' '));
}

#[test]
fn invalid_filters_table_is_reported() {
    let mut h = Harness::new();
    let error = h.try_init(&[("filters", "{ a = 1 }")]).unwrap_err();
    assert!(
        error.starts_with("config table [filters] is invalid"),
        "{error}"
    );
}

#[test]
fn max_results_is_clamped() {
    let cases = [
        ("1", "maxResults=5"),
        ("500", "maxResults=100"),
        ("42", "maxResults=42"),
        ("abc", "maxResults=30"),
    ];
    for (value, expected) in cases {
        let mut h = Harness::new();
        h.init_with(&[("max_results", value)]);
        assert!(
            h.last_url().ends_with(expected),
            "{value}: {}",
            h.last_url()
        );
    }
    let mut h = Harness::new();
    h.init();
    assert!(h.last_url().ends_with("maxResults=30"));
}

#[test]
fn typing_stores_the_draft_and_enter_runs_the_search() {
    let mut h = Harness::new();
    h.init();
    let before = h.request_count();
    h.input("log");
    assert_eq!(h.request_count(), before);

    h.submit("log\"in\\");
    assert_eq!(
        decode(&encoded(&h.last_url())),
        r#"(assignee = currentUser() AND resolution = Unresolved) AND text ~ "log\\\"in\\\\" ORDER BY updated DESC"#
    );
    assert!(encoded(&h.last_url()).contains("text%20~%20%22log%5C%5C%5C%22in%5C%5C%5C%5C%22"));
    let card = h.send(Event::InputChanged(field("other", "ignored")));
    assert_eq!(ids(&card).len(), 3);
}

#[test]
fn issue_keys_search_that_issue_alone() {
    let mut h = Harness::new();
    h.init();
    h.submit("  demo-12 ");
    assert_eq!(decode(&encoded(&h.last_url())), "key = DEMO-12");
    h.submit("DEMO-1 OR project = X");
    assert!(decode(&encoded(&h.last_url())).starts_with("(assignee"));
    h.submit("");
    assert_eq!(
        decode(&encoded(&h.last_url())),
        "assignee = currentUser() AND resolution = Unresolved ORDER BY updated DESC"
    );
}

#[test]
fn chip_switch_keeps_the_search_text() {
    let mut h = Harness::new();
    h.init();
    h.submit("docs");
    h.action("filter-done");
    assert!(decode(&encoded(&h.last_url())).contains("text ~ \"docs\""));
    assert_eq!(metric(&h.action("filter-done")).label, "Resultados");
}
