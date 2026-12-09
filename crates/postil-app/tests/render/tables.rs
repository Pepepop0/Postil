//! Table alignment and navigation in the editor.

use super::support::*;

#[test]
fn table_format_aligns_columns() {
    let source = "|Nome|Qtd|Obs|\n|:--|--:|:-:|\n|Maçã|12|ok|\n|日本語|3|😀 x|";
    let aligned = align_table(source);

    assert_eq!(
        aligned,
        "| Nome   | Qtd | Obs  |\n\
         | :----- | --: | :--: |\n\
         | Maçã   |  12 |  ok  |\n\
         | 日本語 |   3 | 😀 x |"
    );
    assert_eq!(align_table(&aligned), aligned, "aligning is idempotent");

    // A literal pipe stays inside its cell; short rows are padded; no divider row needed.
    assert_eq!(
        align_table("| a \\| b | c |\n| d |"),
        "| a \\| b | c   |\n| d      |     |"
    );
}

#[test]
fn table_navigation_model_moves_cells_and_adds_rows() {
    let text = "| a | b |\n| --- | --- |\n| é | 😀 |";

    let edit = table_tab(text, 2, Step::Next).expect("in a table");
    let next = applied(text, &edit);
    assert_eq!(&next[edit.select.clone()], "b");

    // Tab in the last cell appends an empty row and puts the caret in its first cell.
    let last = text.len() - 2;
    let edit = table_tab(text, last, Step::Next).expect("in a table");
    let next = applied(text, &edit);
    assert!(next.ends_with("\n|     |     |"), "{next}");
    assert!(edit.select.is_empty() && edit.select.start == next.len() - 11);

    // Enter on a filled row adds one below; on an empty row it removes it.
    let edit = table_enter(text, 2).expect("in a table");
    assert_eq!(
        applied(text, &edit),
        "| a   | b   |\n| --- | --- |\n|     |     |\n| é   | 😀  |"
    );
    let with_empty = "| a | b |\n| --- | --- |\n|   |   |";
    let edit = table_enter(with_empty, with_empty.len() - 2).expect("in a table");
    assert_eq!(applied(with_empty, &edit), "| a | b |\n| --- | --- |\n");
    assert!(table_tab("not a table", 2, Step::Next).is_none());
    assert!(table_enter("not a table", 2).is_none());
}

/// The table editor's text and its selected text.
fn table_state(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) -> (String, String) {
    editor.read_with(cx, |e, _| {
        (e.text().to_string(), e.selected_text().to_string())
    })
}

fn tab_in_the_last_cell_adds_a_row(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Tab in the last cell adds a row; typing fills the empty cell.
    cx.simulate_keystrokes("tab tab");
    let (text, selected) = table_state(editor, cx);
    assert_eq!(
        text,
        "antes\n| a   | b   |\n| --- | --- |\n| é   | 😀  |\n|     |     |\ndepois"
    );
    assert_eq!(selected, "");
    cx.simulate_keystrokes("x->ç tab x->ã tab");
    assert_eq!(
        table_state(editor, cx).0,
        "antes\n| a   | b   |\n| --- | --- |\n| é   | 😀  |\n| ç   | ã   |\n|     |     |\ndepois"
    );
}

fn enter_on_an_empty_row_leaves_the_table(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Enter on the empty row leaves the table, removing the row.
    cx.simulate_keystrokes("enter");
    assert_eq!(
        table_state(editor, cx).0,
        "antes\n| a   | b   |\n| --- | --- |\n| é   | 😀  |\n| ç   | ã   |\n\ndepois"
    );
    cx.simulate_keystrokes("x->é");
    assert!(
        table_state(editor, cx).0.contains("|\né\ndepois"),
        "typing continues outside the table"
    );
}

fn enter_on_a_filled_row_adds_one_below(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Enter on a filled row adds an empty one below it and the caret goes to its first cell
    // (typing does not realign until the next Tab or Enter).
    let inside = table_state(editor, cx).0.find("ç").expect("filled row");
    editor.update(cx, |e, cx| e.select(inside..inside, cx));
    cx.simulate_keystrokes("enter x->ñ");
    assert!(
        table_state(editor, cx)
            .0
            .contains("| ç   | ã   |\n| ñ    |     |\né"),
        "{:?}",
        table_state(editor, cx).0
    );
}

fn shift_tab_in_the_first_cell_stays(editor: &Entity<TextEditor>, cx: &mut VisualTestContext) {
    // Shift+Tab in the first cell stays where it is.
    editor.update(cx, |e, cx| e.select(8..8, cx));
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(table_state(editor, cx).1, "a");
}

#[gpui::test]
fn tab_moves_between_cells_and_enter_adds_row(cx: &mut TestAppContext) {
    let (editor, cx) = image_window(
        cx,
        None,
        "antes\n| a | b |\n| --- | --- |\n| é | 😀 |\ndepois",
    );
    editor.update(cx, |e, cx| e.select(8..8, cx));

    // Tab aligns the whole table and selects the next cell's content.
    cx.simulate_keystrokes("tab");
    let (text, selected) = table_state(&editor, cx);
    assert_eq!(
        text,
        "antes\n| a   | b   |\n| --- | --- |\n| é   | 😀  |\ndepois"
    );
    assert_eq!(selected, "b");
    cx.simulate_keystrokes("tab");
    assert_eq!(
        table_state(&editor, cx).1,
        "é",
        "the divider row is skipped"
    );
    cx.simulate_keystrokes("tab");
    assert_eq!(table_state(&editor, cx).1, "😀");
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(table_state(&editor, cx).1, "é");
    tab_in_the_last_cell_adds_a_row(&editor, cx);
    enter_on_an_empty_row_leaves_the_table(&editor, cx);
    enter_on_a_filled_row_adds_one_below(&editor, cx);
    shift_tab_in_the_first_cell_stays(&editor, cx);
}
