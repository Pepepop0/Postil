//! Markdown reading mode: blocks, multibyte text, tables and images.

use super::support::*;

#[test]
fn markdown_shows_raw_html_as_text() {
    let blocks = parse("<script>alert(1)</script>\n\nhello <b>bold</b> world");

    let texts: Vec<&str> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        texts,
        ["<script>alert(1)</script>", "hello <b>bold</b> world"]
    );
}

#[test]
fn markdown_builds_headings_lists_and_links() {
    let blocks = parse("# Title\n\n- one\n- **two** [x](https://e.com)\n\n1. first\n\n`c`");

    let Block::Text(heading) = &blocks[0] else {
        panic!("{blocks:?}")
    };
    assert_eq!(heading.kind, TextKind::Heading(1));
    let Block::Text(second) = &blocks[2] else {
        panic!("{blocks:?}")
    };
    assert_eq!(second.text, "two x");
    assert_eq!(second.spans[0].range, 0..3);
    assert!(second.spans[0].style.bold);
    assert_eq!(second.spans[1].link.as_deref(), Some("https://e.com"));
    let Block::Text(ordered) = &blocks[3] else {
        panic!("{blocks:?}")
    };
    assert_eq!(
        ordered.kind,
        TextKind::ListItem {
            depth: 0,
            marker: "1.".into()
        }
    );
}

#[test]
fn markdown_marks_blockquote_paragraphs() {
    let blocks = parse("> quoted\n\nplain");

    let quotes: Vec<(bool, &str)> = blocks
        .iter()
        .filter_map(|b| match b {
            Block::Text(t) => Some((t.quote, t.text.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(quotes, [(true, "quoted"), (false, "plain")]);
}

/// Every span lies on char boundaries and covers the right words.
fn assert_inline_spans(block: &Block) {
    let Block::Text(mixed) = block else {
        panic!("{block:?}")
    };
    let spans: Vec<(&str, bool, bool, bool, Option<&str>)> = mixed
        .spans
        .iter()
        .map(|s| {
            let style = s.style;
            (
                &mixed.text[s.range.clone()],
                style.bold,
                style.code,
                style.strike,
                s.link.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        spans,
        [
            ("negrito é", true, false, false, None),
            ("código é", false, true, false, None),
            ("riscado ã", false, false, true, None),
            ("lnk é", false, false, false, Some("https://x.org/é")),
        ]
    );
}

#[test]
fn markdown_keeps_multibyte_headings_and_trailing_blocks() {
    let source = "# Título é\n\n#### Quarto nível\n\nParágrafo final\n\n- item é\n- outro ñ 😀\n\n\
        1. ordem ç\n\n> citação é\n\n```\ncódigo é 😀\n```\n\n---\n\n\
        texto **negrito é** `código é` ~~riscado ã~~ [lnk é](https://x.org/é)\n\núltimo parágrafo 😀";
    let blocks = parse(source);

    assert_eq!(
        texts(&blocks),
        [
            "Título é",
            "Quarto nível",
            "Parágrafo final",
            "item é",
            "outro ñ 😀",
            "ordem ç",
            "citação é",
            "code:código é 😀",
            "rule",
            "texto negrito é código é riscado ã lnk é",
            "último parágrafo 😀",
        ]
    );
    let Block::Text(fourth) = &blocks[1] else {
        panic!("{blocks:?}")
    };
    assert_eq!(fourth.kind, TextKind::Heading(4));

    assert_inline_spans(&blocks[9]);
    let Block::Text(quote) = &blocks[6] else {
        panic!("{blocks:?}")
    };
    assert!(quote.quote);
}

#[test]
fn markdown_multibyte_never_loses_trailing_text() {
    for tail in ["", "é", "😀", "ção", "日本語"] {
        let source = format!("#### Quarto nível{tail}\n\nDepois{tail}");
        assert_eq!(
            texts(&parse(&source)),
            [format!("Quarto nível{tail}"), format!("Depois{tail}")]
        );
    }
    // No blank line between blocks, CRLF line ends and trailing spaces.
    assert_eq!(
        texts(&parse("## é\r\nlinha ã  \r\n- ç\r\n")),
        ["é", "linha ã", "ç"]
    );
}

#[test]
fn markdown_builds_tables_and_images() {
    let source = "| Nome | Qtd |\n|:--|--:|\n| Maçã **é** | 12 |\n| 日本語 | 😀 |\n\n\
        texto antes ![logo é](anexos/a.png) depois";
    let blocks = parse(source);

    let Block::Table(table) = &blocks[0] else {
        panic!("{blocks:?}")
    };
    assert_eq!(table.aligns, [Some(Align::Left), Some(Align::Right)]);
    let cells = |row: &[postil_app::render::markdown::TextBlock]| -> Vec<String> {
        row.iter().map(|c| c.text.clone()).collect()
    };
    assert_eq!(cells(&table.head), ["Nome", "Qtd"]);
    assert_eq!(cells(&table.rows[0]), ["Maçã é", "12"]);
    assert_eq!(cells(&table.rows[1]), ["日本語", "😀"]);
    assert!(table.rows[0][0].spans[0].style.bold);
    assert_eq!(
        texts(&blocks[1..]),
        ["texto antes", "image:logo é:anexos/a.png", "depois"]
    );
}

#[test]
fn block_cache_parses_a_source_once_however_often_it_renders() {
    use postil_app::render::markdown::BlockCache;

    let cache = BlockCache::default();
    let source = "# Título é\n\ncorpo **ã**\n\n| a | b |\n|---|---|\n| 1 | 2 |";
    let first = cache.blocks(source);
    for _ in 0..50 {
        assert!(std::rc::Rc::ptr_eq(&first, &cache.blocks(source)));
    }
    assert_eq!(cache.parses(), 1);

    // A different source is parsed; the first one stays cached.
    let other = cache.blocks("outro");
    assert_eq!(cache.parses(), 2);
    assert_ne!(*other, *first);
    cache.blocks(source);
    assert_eq!(cache.parses(), 2);
}
