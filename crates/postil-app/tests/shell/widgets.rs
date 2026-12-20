use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    ClipboardItem, InteractiveElement, IntoElement, Modifiers, Render, Styled, TestAppContext,
    Window, div, point, px,
};
use postil_app::widgets::{
    Choice, Dropdown, DropdownEvent, Segmented, SegmentedEvent, Switch, SwitchEvent, TextField,
    TextFieldEvent, Tooltip, TooltipExt,
};

use crate::support::{collect, show};

/// A point inside the 20 px padded bench, on the first row of the widget.
fn first_row() -> gpui::Point<gpui::Pixels> {
    point(px(32.0), px(30.0))
}

#[gpui::test]
fn switch_toggles_on_click_and_space(cx: &mut TestAppContext) {
    let (switch, cx) = show(cx, |_, cx| Switch::new(false, cx));
    let events = collect(cx, &switch);

    cx.simulate_click(first_row(), Modifiers::none());
    assert!(switch.read_with(cx, |s, _| s.is_on()));
    // The click focused it, so the keys reach it.
    cx.simulate_keystrokes("space");
    assert!(!switch.read_with(cx, |s, _| s.is_on()));
    cx.simulate_keystrokes("enter");
    assert!(switch.read_with(cx, |s, _| s.is_on()));
    assert_eq!(
        *events.borrow(),
        [
            SwitchEvent::Toggled(true),
            SwitchEvent::Toggled(false),
            SwitchEvent::Toggled(true)
        ]
    );

    // A programmatic change is silent.
    switch.update(cx, |s, cx| s.set_on(false, cx));
    assert_eq!(events.borrow().len(), 3);
}

fn choices() -> Vec<Choice> {
    vec![
        Choice::new("a", "Alpha"),
        Choice::new("b", "Beta"),
        Choice::new("c", "Gamma"),
    ]
}

#[gpui::test]
fn segmented_selects_one(cx: &mut TestAppContext) {
    let (segmented, cx) = show(cx, |_, _| Segmented::new(choices(), Some("a")));
    let events = collect(cx, &segmented);

    // Sweep the control left to right: each segment reports once, however many clicks land on it.
    for x in (22..400).step_by(2) {
        cx.simulate_click(point(px(x as f32), px(33.0)), Modifiers::none());
    }
    assert_eq!(
        *events.borrow(),
        [
            SegmentedEvent::Selected("b".into()),
            SegmentedEvent::Selected("c".into())
        ]
    );
    let selected = segmented.read_with(cx, |s, _| s.selected_value().cloned());
    assert_eq!(selected.as_deref(), Some("c"));
}

#[gpui::test]
fn dropdown_opens_and_selects_with_keyboard(cx: &mut TestAppContext) {
    let (dropdown, cx) = show(cx, |window, cx| {
        Dropdown::new(choices(), Some("b"), window, cx)
    });
    let events = collect(cx, &dropdown);
    let is_open = |cx: &mut gpui::VisualTestContext| dropdown.read_with(cx, |d, _| d.is_open());

    cx.simulate_click(first_row(), Modifiers::none());
    assert!(is_open(cx), "a click opens the menu");

    // The highlight starts on the selection; Down moves to the next option, Enter picks it.
    cx.simulate_keystrokes("down enter");
    assert!(!is_open(cx));
    assert_eq!(*events.borrow(), [DropdownEvent::Selected("c".into())]);

    // From the keyboard: open, wrap past the end to the first option, pick it.
    cx.simulate_keystrokes("space down enter");
    assert_eq!(
        events.borrow().last(),
        Some(&DropdownEvent::Selected("a".into()))
    );

    // Escape closes without choosing; so does a click elsewhere.
    cx.simulate_keystrokes("space down escape");
    assert!(!is_open(cx));
    cx.simulate_keystrokes("space");
    assert!(is_open(cx));
    cx.simulate_click(point(px(700.0), px(500.0)), Modifiers::none());
    assert!(!is_open(cx));
    assert_eq!(events.borrow().len(), 2, "closing never selects");
}

fn type_in(cx: &mut gpui::VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
}

#[gpui::test]
fn text_field_edits_selects_and_submits(cx: &mut TestAppContext) {
    let (field, cx) = show(cx, |window, cx| {
        TextField::new("", window, cx).with_placeholder("Digite")
    });
    let events = collect(cx, &field);
    let text = |cx: &mut gpui::VisualTestContext| field.read_with(cx, |f, _| f.text().to_string());

    cx.simulate_click(first_row(), Modifiers::none());
    type_in(cx, "h e l l o");
    assert_eq!(text(cx), "hello");
    assert_eq!(
        events.borrow().last(),
        Some(&TextFieldEvent::Changed("hello".into()))
    );

    // Editing keys: Backspace, Home, Delete, End.
    type_in(cx, "backspace home delete end");
    assert_eq!(text(cx), "ell");

    // Selecting with shift+arrows and replacing the selection.
    type_in(cx, "home shift-right shift-right x");
    assert_eq!(text(cx), "xl");

    // Select all, copy, move to the end and paste.
    type_in(cx, "ctrl-a ctrl-c end ctrl-v");
    assert_eq!(text(cx), "xlxl");
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("xl")
    );
    // Cut removes the selection and fills the clipboard.
    type_in(cx, "shift-home ctrl-x");
    assert_eq!(text(cx), "");
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("xlxl")
    );

    // Enter submits what is there; Escape goes back to the submitted text.
    type_in(cx, "o k enter");
    assert_eq!(
        events.borrow().last(),
        Some(&TextFieldEvent::Submitted("ok".into()))
    );
    type_in(cx, "z escape");
    assert_eq!(text(cx), "ok");
    assert_eq!(events.borrow().last(), Some(&TextFieldEvent::Cancelled));
}

#[gpui::test]
fn text_field_pastes_one_line_and_blurs_with_its_text(cx: &mut TestAppContext) {
    let (field, cx) = show(cx, |window, cx| TextField::new("ab", window, cx));
    let events = collect(cx, &field);
    cx.simulate_click(first_row(), Modifiers::none());
    cx.write_to_clipboard(ClipboardItem::new_string("x\ny".to_string()));
    type_in(cx, "end ctrl-v");
    assert_eq!(field.read_with(cx, |f, _| f.text().to_string()), "abx y");

    cx.update(|window, cx| window.blur(cx));
    // Focus listeners run when the next frame is drawn.
    cx.simulate_mouse_move(point(px(500.0), px(500.0)), None, Modifiers::none());
    assert_eq!(
        events.borrow().last(),
        Some(&TextFieldEvent::Blurred("abx y".into()))
    );
}

#[gpui::test]
fn text_field_masks_secrets_and_refuses_to_copy_them(cx: &mut TestAppContext) {
    let (field, cx) = show(cx, |window, cx| TextField::new("", window, cx).secret());
    cx.simulate_click(first_row(), Modifiers::none());
    cx.write_to_clipboard(ClipboardItem::new_string("clipboard".to_string()));
    type_in(cx, "p w ctrl-a ctrl-c");
    assert_eq!(field.read_with(cx, |f, _| f.text().to_string()), "pw");
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("clipboard"),
        "a secret never reaches the clipboard"
    );
}

struct Hoverable;

impl Render for Hoverable {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .id("hover-me")
            .size(px(80.0))
            .tooltip_with_keys("Pesquisar e executar", &["/", "Ctrl Shift P"])
    }
}

#[gpui::test]
fn tooltip_shows_after_500ms(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(0));
    let counter = shown.clone();
    cx.update(|cx| {
        cx.observe_new(move |_: &mut Tooltip, _, _| counter.set(counter.get() + 1))
            .detach();
    });
    let (_, cx) = show(cx, |_, _| Hoverable);

    cx.simulate_mouse_move(point(px(40.0), px(40.0)), None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(499));
    cx.run_until_parked();
    assert_eq!(shown.get(), 0, "still waiting at 499 ms");
    cx.executor().advance_clock(Duration::from_millis(1));
    cx.run_until_parked();
    assert_eq!(shown.get(), 1, "built at 500 ms");
}
