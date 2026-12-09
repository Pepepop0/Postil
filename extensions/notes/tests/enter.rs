mod common;

use common::{Harness, input, items, markdown};

#[test]
fn enter_in_search_opens_the_selected_note() {
    let mut h = Harness::new();
    h.init();
    for title in ["Alfa", "Beta"] {
        h.tick(100);
        h.make_note(title, title);
    }
    h.action("back");
    let card = h.action("select-down");
    let selected = items(&card)
        .into_iter()
        .find(|item| item.selected)
        .expect("one note is selected");

    let card = h.submit("search", "");
    assert_eq!(input(&card, "title").unwrap().value, selected.title);
    assert_eq!(markdown(&card).source, selected.title);
}
