use jira::adf::{UNSUPPORTED, to_markdown};
use jira::jql::escape_literal;
use jira::key::IssueKey;
use jira::time::{Local, format_duration, monday_of, parse_timestamp, ymd};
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
    for bad in [
        "",
        "A-1",
        "1AB-2",
        "AB-",
        "AB-1x",
        "AB_C-1",
        "AB-1 OR x",
        "../x-1",
        "AB-1/worklog",
    ] {
        assert!(IssueKey::parse(bad).is_none(), "{bad}");
    }
}

#[test]
fn jql_literals_escape_backslash_quote_and_controls() {
    assert_eq!(escape_literal("a\"b\\c\nd"), "a\\\"b\\\\c d");
}
