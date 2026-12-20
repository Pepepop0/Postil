use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualContext, VisualTestContext};
use postil_app::app::{CardState, Hub};
use postil_host::{Card, Component, MarkdownDoc, Update};

use crate::support::{home_with, open, type_text};

fn open_palette(hub: &Entity<Hub>, cx: &mut VisualTestContext) {
    hub.update_in(cx, |hub, window, cx| hub.open_palette(window, cx));
    cx.run_until_parked();
}

fn palette_open(hub: &Entity<Hub>, cx: &mut VisualTestContext) -> bool {
    hub.read_with(cx, |hub, _| hub.palette_open())
}

fn labels(hub: &Entity<Hub>, cx: &mut VisualTestContext) -> Vec<String> {
    let view = hub.read_with(cx, |hub, _| hub.palette_view()).unwrap();
    view.read_with(cx, |view, _| {
        view.labels().into_iter().map(String::from).collect()
    })
}

/// One card (`alpha`, active) and one extension that is installed but off (`beta`).
fn alpha_on_beta_off() -> crate::fakes::Home {
    home_with(&["alpha", "beta"], &["alpha"])
}

#[gpui::test]
fn filters_actions_and_cards_ignoring_case_and_accents(cx: &mut TestAppContext) {
    let home = alpha_on_beta_off();
    let (hub, cx) = open(cx, &home);
    open_palette(&hub, cx);
    assert_eq!(
        labels(&hub, cx),
        [
            "Abrir Configurações",
            "Ligar organizar canvas",
            "Desativar Ext alpha",
            "Ativar Ext beta",
            "Ir para alpha",
        ]
    );

    // Accents in the label, none typed.
    type_text(cx, "configuracoes");
    assert_eq!(labels(&hub, cx), ["Abrir Configurações"]);
    cx.simulate_keystrokes("escape");

    // Case: lowercase typed against capitalized labels; prefix matches come first.
    open_palette(&hub, cx);
    type_text(cx, "ativar");
    assert_eq!(labels(&hub, cx), ["Ativar Ext beta", "Desativar Ext alpha"]);
    cx.simulate_keystrokes("escape");

    open_palette(&hub, cx);
    type_text(cx, "ir para");
    assert_eq!(labels(&hub, cx), ["Ir para alpha"]);
}

#[gpui::test]
fn enter_runs_selected(cx: &mut TestAppContext) {
    let home = alpha_on_beta_off();
    let (hub, cx) = open(cx, &home);

    // Typing narrows the list to the organize action, which Enter runs.
    open_palette(&hub, cx);
    type_text(cx, "organizar");
    cx.simulate_keystrokes("enter");
    assert!(!palette_open(&hub, cx));
    assert!(hub.read_with(cx, |hub, _| hub.organize_mode()));

    // The label follows the state; Down moves to it from the first entry.
    open_palette(&hub, cx);
    let view = hub.read_with(cx, |hub, _| hub.palette_view()).unwrap();
    cx.simulate_keystrokes("down");
    assert_eq!(
        view.read_with(cx, |view, _| view.selected_label().map(String::from))
            .as_deref(),
        Some("Desligar organizar canvas")
    );
    cx.simulate_keystrokes("enter");
    assert!(!hub.read_with(cx, |hub, _| hub.organize_mode()));

    // Enabling an extension from the palette adds its card.
    open_palette(&hub, cx);
    type_text(cx, "ativar ext beta");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let ids = hub.read_with(cx, |hub, _| {
        hub.cards.iter().map(|c| c.id.clone()).collect::<Vec<_>>()
    });
    assert_eq!(ids, ["alpha", "beta"]);

    // "Ir para" expands the card and focuses it.
    open_palette(&hub, cx);
    type_text(cx, "ir para beta");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        hub.read_with(cx, |hub, _| hub.expanded_id().map(String::from))
            .as_deref(),
        Some("beta")
    );
    let focus = hub
        .read_with(cx, |hub, _| hub.cards[1].focus.clone())
        .unwrap();
    assert!(cx.update(|window, _| focus.is_focused(window)));
}

fn editable_document() -> Update {
    Update {
        extension: "doc".to_string(),
        result: Ok(Card {
            title: "Doc".to_string(),
            body: vec![Component::Markdown(MarkdownDoc {
                source: String::new(),
                editable: true,
                toggle_action: None,
                images: false,
            })],
            buttons: Vec::new(),
            shortcuts: Vec::new(),
            refresh_secs: None,
            notice: None,
            side_panel: None,
            detail: Vec::new(),
        }),
    }
}

struct Sink;

impl postil_app::render::CommandSink for Sink {
    fn send(&self, _: postil_host::Command) {}
}

#[gpui::test]
fn ctrl_shift_p_opens_anywhere_slash_only_without_text_focus(cx: &mut TestAppContext) {
    let home = home_with(&[], &[]);
    let (hub, cx) = open(cx, &home);

    // Nothing focused: both open it.
    cx.simulate_keystrokes("/");
    assert!(palette_open(&hub, cx), "slash with no text focus");
    cx.simulate_keystrokes("escape");
    assert!(!palette_open(&hub, cx));
    cx.simulate_keystrokes("ctrl-shift-p");
    assert!(palette_open(&hub, cx));
    // Inside the palette's own field `/` is just text.
    type_text(cx, "/");
    assert_eq!(labels(&hub, cx), Vec::<String>::new());
    cx.simulate_keystrokes("escape");

    // An editor has the focus: Ctrl+Shift+P still opens, `/` is typed.
    hub.update_in(cx, |hub, window, cx| {
        hub.add_card(CardState::with_sink("doc", "Doc", Rc::new(Sink)), cx);
        hub.apply(editable_document(), window, cx);
    });
    cx.run_until_parked();
    let editor = hub.read_with(cx, |hub, _| hub.cards[0].widgets.documents[&0].clone());
    cx.focus(&editor);
    cx.simulate_keystrokes("/");
    assert!(!palette_open(&hub, cx), "slash is text inside an editor");
    cx.simulate_keystrokes("ctrl-shift-p");
    assert!(
        palette_open(&hub, cx),
        "Ctrl+Shift+P works inside an editor"
    );
    cx.simulate_keystrokes("escape");
    assert!(!palette_open(&hub, cx));
}

#[gpui::test]
fn does_not_open_over_a_modal(cx: &mut TestAppContext) {
    let home = alpha_on_beta_off();
    let (hub, cx) = open(cx, &home);
    hub.update_in(cx, |hub, window, cx| hub.open_settings(window, cx));
    cx.run_until_parked();

    cx.simulate_keystrokes("ctrl-shift-p");
    open_palette(&hub, cx);
    assert!(!palette_open(&hub, cx));
    assert!(hub.read_with(cx, |hub, _| hub.settings_open()));

    // The other way around: Settings does not stack over the palette either.
    cx.simulate_keystrokes("escape");
    open_palette(&hub, cx);
    assert!(palette_open(&hub, cx));
    hub.update_in(cx, |hub, window, cx| hub.open_settings(window, cx));
    assert!(!hub.read_with(cx, |hub, _| hub.settings_open()));
}
