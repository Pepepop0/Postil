//! Live Markdown styling.

use super::support::*;

const STYLED: &str = "# Título 😀\n**negrito é** e `código` ~~x~~ [lnk](http://x)\n> citação\n- [x] tarefa é\n```\ncódigo é\n```";

fn styled() -> (Vec<LineStyle>, Vec<&'static str>) {
    (style_document(STYLED), STYLED.split('\n').collect())
}

/// The displayed text covered by the first run whose look matches.
fn run_text(shown: &Projection, pick: impl Fn(&Look) -> bool) -> &str {
    let (range, _) = shown.runs.iter().find(|(_, look)| pick(look)).expect("run");
    &shown.text[range.clone()]
}

#[test]
fn live_style_spans_hide_markers_off_caret_line() {
    let (styles, lines) = styled();
    assert_eq!(styles[0].kind, LineKind::Heading(1));
    assert_eq!(styles[2].kind, LineKind::Quote);
    assert_eq!(styles[4].kind, LineKind::Fence);
    assert_eq!(styles[5].kind, LineKind::Code);

    // Off the caret line markers leave the text; the runs follow the displayed offsets.
    let shown = styles[1].project(lines[1], false);
    assert_eq!(shown.text, "negrito é e código x lnk");
    assert_eq!(run_text(&shown, |l| l.bold), "negrito é");
    assert_eq!(run_text(&shown, |l| l.code), "código");
    assert_eq!(run_text(&shown, |l| l.strike), "x");
    assert_eq!(run_text(&shown, |l| l.link), "lnk");

    // Heading, quote and fence markers go too; list markers stay.
    assert_eq!(styles[0].project(lines[0], false).text, "Título 😀");
    assert_eq!(styles[2].project(lines[2], false).text, "citação");
    assert_eq!(styles[4].project(lines[4], false).text, "");
    let done = styles[3].project(lines[3], false);
    assert_eq!(done.text, "- [x] tarefa é");
    assert!(done.runs.iter().any(|(_, look)| look.done));
}

#[test]
fn live_style_shows_dimmed_markers_on_the_caret_line() {
    let (styles, lines) = styled();

    let revealed = styles[1].project(lines[1], true);
    assert_eq!(revealed.text, lines[1]);
    assert!(revealed.hidden.is_empty());
    let dimmed: Vec<&str> = revealed
        .runs
        .iter()
        .filter(|(_, look)| look.marker)
        .map(|(range, _)| &lines[1][range.clone()])
        .collect();
    assert_eq!(
        dimmed,
        ["**", "**", "`", "`", "~~", "~~", "[", "](http://x)"]
    );
}

#[test]
fn live_style_caret_math_maps_displayed_offsets_to_source() {
    let (styles, lines) = styled();

    let map = styles[1].project(lines[1], false);
    for display in (0..=map.text.len()).filter(|d| map.text.is_char_boundary(*d)) {
        let source_at = map.to_source(display);
        assert!(
            lines[1].is_char_boundary(source_at),
            "{display} -> {source_at}"
        );
        assert_eq!(
            map.to_display(source_at),
            display,
            "round trip of {display}"
        );
    }
    assert_eq!(map.to_source(0), 2, "the caret lands after the hidden `**`");
    assert_eq!(Projection::hide_all("![x](a.png)").text, "");
}

#[gpui::test]
fn live_style_hides_markers_in_the_painted_lines(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "**á** `b`\n**é**");

    let painted = |cx: &mut VisualTestContext| {
        editor.read_with(cx, |e, _| (e.painted_text(0), e.painted_text(1)))
    };
    assert_eq!(
        painted(cx),
        (Some("á b".to_string()), Some("**é**".to_string()))
    );
    cx.simulate_keystrokes("up");
    assert_eq!(
        painted(cx),
        (Some("**á** `b`".to_string()), Some("é".to_string()))
    );

    // Clicking on a hidden-marker line lands on the right source offset.
    cx.simulate_keystrokes("down");
    let target = at(&editor, cx, 12);
    click(cx, target, 1);
    assert_eq!(cursor(&editor, cx), 12);
}

#[gpui::test]
fn frames_reuse_line_projections_until_the_text_changes(cx: &mut TestAppContext) {
    let (editor, cx) = open_doc(cx, "# a\n**b** é\n`c`\nd");
    let built = |cx: &mut VisualTestContext| editor.read_with(cx, |e, _| e.projections_built());

    // Every frame after the first reuses the lines that are off the caret line.
    let first = built(cx);
    assert!(first > 0);
    for _ in 0..10 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    assert_eq!(built(cx), first);

    // Moving the caret to another line does not recompute the other lines either.
    cx.simulate_keystrokes("up");
    assert!(built(cx) <= first + 1);
    let after_move = built(cx);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(built(cx), after_move);

    // An edit invalidates the cache, which is rebuilt once.
    cx.simulate_keystrokes("x");
    let edited = built(cx);
    assert!(edited <= first);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert_eq!(built(cx), edited);
}
