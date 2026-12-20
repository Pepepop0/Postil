use super::*;

#[test]
fn deleting_backward_removes_a_whole_grapheme() {
    let mut line = Line::new("ae\u{301}");
    assert!(line.delete_backward());
    assert_eq!(line.text(), "a");
    assert!(line.delete_backward());
    assert!(!line.delete_backward(), "nothing left before the cursor");
}

#[test]
fn selecting_past_the_anchor_flips_the_selection() {
    let mut line = Line::new("hello");
    line.move_to(2);
    line.select_to(4);
    assert_eq!(line.selection(), 2..4);
    line.select_to(0);
    assert_eq!(line.selection(), 0..2);
    assert!(line.reversed());
    assert_eq!(line.cursor(), 0);
}

#[test]
fn arrows_collapse_a_selection_to_its_edge() {
    let mut line = Line::new("hello");
    line.select_all();
    line.move_left();
    assert_eq!(line.selection(), 0..0);
    line.select_all();
    line.move_right();
    assert_eq!(line.selection(), 5..5);
}

#[test]
fn insert_replaces_the_selection_and_marked_text_wins_over_it() {
    let mut line = Line::new("abcd");
    line.move_to(1);
    line.select_to(3);
    line.insert(None, "X");
    assert_eq!((line.text(), line.cursor()), ("aXd", 2));

    line.replace_and_mark(None, "é", None);
    assert_eq!(line.marked(), Some(2..4));
    line.replace_and_mark(None, "ê", None);
    assert_eq!(
        line.text(),
        "aXêd",
        "the composition is replaced, not appended"
    );
    line.insert(None, "ê!");
    assert_eq!((line.text(), line.marked()), ("aXê!d", None));
}

#[test]
fn composition_selection_is_relative_to_the_inserted_text() {
    let mut line = Line::new("A\u{1F642}Z");
    line.replace_and_mark(Some(1..5), "é\u{1F642}", Some(1..3));
    assert_eq!(line.text(), "Aé\u{1F642}Z");
    assert_eq!(line.selection(), 3..7);
}

#[test]
fn utf16_offsets_count_surrogate_pairs() {
    let line = Line::new("e\u{1F642}\u{6F22}");
    assert_eq!(line.utf16_len(), 4);
    assert_eq!(line.range_from_utf16(&(1..3)), 1..5);
    assert_eq!(line.range_to_utf16(&(5..8)), 3..4);
}

#[test]
fn masked_display_has_one_bullet_per_grapheme_and_maps_offsets() {
    let line = Line::new("ae\u{301}b");
    assert_eq!(line.display(true), "\u{2022}\u{2022}\u{2022}");
    let shown = line.display_offset(4, true);
    assert_eq!(shown, 2 * MASK.len_utf8());
    assert_eq!(line.text_offset(shown, true), 4);
    assert_eq!(line.text_offset(1000, true), line.text().len());
    assert_eq!(line.display_offset(3, false), 3);
}
