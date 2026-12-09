use jira::adf::{UNSUPPORTED, to_markdown};
use jira::jql::{Filter, Sources, build, escape_text};
use jira::key::IssueKey;
use jira::time::{Local, format_duration, monday_of, parse_timestamp, sum_seconds, ymd};
use serde_json::json;

#[test]
fn adf_never_panics_and_degrades_to_text() {
    let odd = [
        json!(null),
        json!(42),
        json!([1, 2]),
        json!({}),
        json!({"type": "doc"}),
        json!({"type": "doc", "content": "nope"}),
        json!({"type": "doc", "content": [null, 3, {"type": 5}, {"type": "paragraph", "content": [{"type": "text"}]}]}),
        json!({"type": "bulletList", "content": [{"type": "paragraph"}]}),
        json!({"type": "heading", "attrs": {"level": 99}, "content": [{"type": "text", "text": "x"}]}),
    ];
    for doc in odd {
        let _ = to_markdown(&doc);
    }
    assert_eq!(to_markdown(&json!("plain")), "plain");
    let table = json!({"type": "doc", "content": [{"type": "table", "content": []}]});
    assert_eq!(to_markdown(&table), UNSUPPORTED);
    let heading = json!({"type": "heading", "attrs": {"level": 99}, "content": [{"type": "text", "text": "x"}]});
    assert_eq!(to_markdown(&heading), "###### x");
}

#[test]
fn adf_deep_nesting_is_bounded() {
    let mut node = json!({"type": "paragraph", "content": [{"type": "text", "text": "deep"}]});
    for _ in 0..200 {
        node = json!({"type": "blockquote", "content": [node]});
    }
    assert!(to_markdown(&json!({"type": "doc", "content": [node]})).contains(UNSUPPORTED));
}

#[test]
fn adf_nested_lists_marks_and_fences() {
    let doc = json!({"type": "doc", "content": [
        {"type": "orderedList", "attrs": {"order": 3}, "content": [
            {"type": "listItem", "content": [
                {"type": "paragraph", "content": [{"type": "text", "text": " both ", "marks": [{"type": "em"}, {"type": "strike"}]}]},
                {"type": "bulletList", "content": [{"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "inner", "marks": [{"type": "code"}]}]}]}]}
            ]}
        ]},
        {"type": "codeBlock", "content": [{"type": "text", "text": "a ``` b"}]}
    ]});
    assert_eq!(
        to_markdown(&doc),
        "3.  ~~*both*~~ \n   - `inner`\n\n````\na ``` b\n````"
    );
}

#[test]
fn timestamps_durations_and_labels() {
    let base = parse_timestamp("2025-11-03T15:00:00Z").unwrap();
    assert_eq!(parse_timestamp("2025-11-03T12:00:00.000-0300"), Some(base));
    assert_eq!(parse_timestamp("2025-11-03T16:00:00+01:00"), Some(base));
    assert_eq!(parse_timestamp("2025-11-03T15:00:00"), None);
    assert_eq!(parse_timestamp("garbage"), None);
    assert_eq!(parse_timestamp("2025-13-03T15:00:00Z"), None);

    assert_eq!(format_duration(0), "0m");
    assert_eq!(format_duration(45), "45s");
    assert_eq!(format_duration(2700), "45m");
    assert_eq!(format_duration(7200), "2h");
    assert_eq!(format_duration(5400), "1h 30m");

    let local = Local {
        now: base,
        offset: 0,
    };
    assert_eq!(local.relative(base - 30), "agora");
    assert_eq!(local.relative(base - 300), "há 5 min");
    assert_eq!(local.relative(base - 3 * 3600), "há 3 h");
    assert_eq!(local.relative(base - 86_400), "ontem");
    assert_eq!(local.relative(base - 14 * 86_400), "20 out");
    assert_eq!(local.relative(base - 400 * 86_400), "29 set 2024");
    assert_eq!(local.day_title(local.today()), "Seg 3 nov");
    assert_eq!(ymd(local.today()), "2025-11-03");
    assert_eq!(monday_of(local.today() + 6), local.today());
    assert_eq!(monday_of(local.today() - 1), local.today() - 7);

    let west = Local {
        now: base - 14 * 3600,
        offset: -3 * 3600,
    };
    assert_eq!(west.today(), local.today() - 1);
}

#[test]
fn issue_keys_are_validated_and_normalized() {
    assert_eq!(IssueKey::parse(" arch-12 ").unwrap().as_str(), "ARCH-12");
    assert_eq!(
        IssueKey::parse("my_proj2-7").unwrap().as_str(),
        "MY_PROJ2-7"
    );
    for bad in [
        "",
        "A-1",
        "1AB-2",
        "AB-",
        "AB-1x",
        "AB-1 OR x",
        "../x-1",
        "AB-1/worklog",
        "_AB-2",
        "AB-1?x",
        "AB-1#x",
        "AB-1%2F",
        "AB.C-1",
        "AB-C-1",
    ] {
        assert!(IssueKey::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn words_shaped_like_keys_search_as_keys() {
    // Documented ambiguity: `utf-8` and `covid-19` look like issue keys, so they are searched
    // as `key = UTF-8` / `key = COVID-19` rather than as text.
    let sources = Sources {
        open_jql: None,
        custom: &[],
    };
    assert_eq!(build(Filter::Open, &sources, "utf-8"), "key = UTF-8");
    assert_eq!(build(Filter::Open, &sources, "covid-19"), "key = COVID-19");
}

#[test]
fn text_search_escapes_both_layers() {
    assert_eq!(escape_text("plain words"), "plain words");
    assert_eq!(
        escape_text("foo: (draft) a+b-c \"q\" \\ x\ny"),
        "foo\\\\: \\\\(draft\\\\) a\\\\+b\\\\-c \\\\\\\"q\\\\\\\" \\\\\\\\ x y"
    );
    for c in "+-&|!(){}[]^~*?:/".chars() {
        assert_eq!(escape_text(&c.to_string()), format!("\\\\{c}"));
    }
}

fn split(jql: &str, text: &str) -> String {
    let sources = Sources {
        open_jql: Some(jql),
        custom: &[],
    };
    build(Filter::Open, &sources, text)
}

#[test]
fn order_by_is_found_with_any_spacing_case_and_outside_quotes() {
    assert_eq!(
        split("project = X ORDER  BY created", "t"),
        "(project = X) AND text ~ \"t\" ORDER BY created"
    );
    assert_eq!(
        split("project = X\nORDER\tBY\n created DESC", "t"),
        "(project = X) AND text ~ \"t\" ORDER BY created DESC"
    );
    assert_eq!(
        split("project = X order by rank", "t"),
        "(project = X) AND text ~ \"t\" ORDER BY rank".replace("ORDER BY", "order by")
    );
    assert_eq!(
        split("summary ~ \"order by\" AND project = X", "t"),
        "(summary ~ \"order by\" AND project = X) AND text ~ \"t\""
    );
    assert_eq!(
        split("summary ~ 'a order by b' ORDER BY rank", "t"),
        "(summary ~ 'a order by b') AND text ~ \"t\" ORDER BY rank"
    );
    assert_eq!(
        split("summary ~ \"say \\\"order by\\\" now\" order by rank", ""),
        "summary ~ \"say \\\"order by\\\" now\" order by rank"
    );
    assert_eq!(
        split("labels = reorder_by AND x = border by", "t"),
        "(labels = reorder_by AND x = border by) AND text ~ \"t\""
    );
    assert_eq!(split("project = X", ""), "project = X");
}

#[test]
fn hostile_numbers_never_panic() {
    let items = json!([
        {"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "one"}]}]},
        {"type": "listItem", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "two"}]}]}
    ]);
    let list = json!({"type": "orderedList", "attrs": {"order": u64::MAX}, "content": items});
    let markdown = to_markdown(&json!({"type": "doc", "content": [list]}));
    assert!(markdown.contains("18446744073709551615. one"), "{markdown}");
    assert_eq!(sum_seconds([u64::MAX, u64::MAX, 5].into_iter()), u64::MAX);
    let local = Local {
        now: u64::MAX,
        offset: i32::MAX,
    };
    let _ = (
        local.today(),
        local.relative(0),
        local.day_title(i64::MAX),
        ymd(i64::MAX),
        monday_of(i64::MAX),
        monday_of(i64::MIN),
    );
}
