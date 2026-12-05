//! Keeps the editors of a card in step with the components the extension returned.

use std::collections::HashSet;
use std::rc::Rc;

use gpui::{AppContext, Context, Window};
use postil_host::{Card, Command, Component, Event, Worker};

use super::card::CardState;
use super::hub::Hub;
use crate::render::{EditorEvent, EditorMode, TextEditor, Widgets};

/// Creates missing editors, refreshes idle ones and drops those no component uses anymore.
pub fn sync(card: &mut CardState, window: &mut Window, cx: &mut Context<Hub>) {
    let CardState {
        last_good,
        widgets,
        worker,
        ..
    } = card;
    let Some(last) = last_good else {
        return;
    };
    let wanted = wanted_widgets(last);
    widgets.retain(|key, _| wanted.contains(key));
    for (ix, component) in last.body.iter().enumerate() {
        match component {
            Component::Markdown(doc) if doc.editable => {
                editable_markdown((widgets, worker), (ix, &doc.source), window, cx)
            }
            Component::Form(form) => {
                for field in 0..form.fields.len() {
                    widgets.entry((ix, field)).or_insert_with(|| {
                        cx.new(|cx| TextEditor::new("", EditorMode::SingleLine, window, cx))
                    });
                }
            }
            _ => {}
        }
    }
}

fn wanted_widgets(card: &Card) -> HashSet<(usize, usize)> {
    let mut wanted = HashSet::new();
    for (ix, component) in card.body.iter().enumerate() {
        match component {
            Component::Markdown(doc) if doc.editable => {
                wanted.insert((ix, 0));
            }
            Component::Form(form) => wanted.extend((0..form.fields.len()).map(|f| (ix, f))),
            _ => {}
        }
    }
    wanted
}

fn editable_markdown(
    (widgets, worker): (&mut Widgets, &Option<Rc<Worker>>),
    (ix, source): (usize, &str),
    window: &mut Window,
    cx: &mut Context<Hub>,
) {
    if let Some(editor) = widgets.get(&(ix, 0)) {
        editor.update(cx, |editor, cx| editor.sync_external(source, window, cx));
        return;
    }
    let editor = cx.new(|cx| TextEditor::new(source, EditorMode::MultiLine, window, cx));
    let worker = worker.clone();
    cx.subscribe(&editor, move |_, _, event: &EditorEvent, _| {
        let EditorEvent::Changed(text) = event;
        if let Some(worker) = &worker {
            worker.send(Command::Event(Event::TextChanged(text.clone())));
        }
    })
    .detach();
    widgets.insert((ix, 0), editor);
}
