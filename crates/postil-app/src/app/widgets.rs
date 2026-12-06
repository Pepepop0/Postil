//! Keeps the editors of a card in step with the components the extension returned.

use std::collections::HashSet;
use std::rc::Rc;

use gpui::{App, AppContext, Context, Entity, Window};
use postil_host::{Command, Component, Event};

use super::card::CardState;
use super::hub::Hub;
use crate::render::{CommandSink, EditorEvent, EditorInit, EditorMode, TextEditor, Widgets};

type Sink = Option<Rc<dyn CommandSink>>;

pub fn sync(card: &mut CardState, window: &mut Window, cx: &mut Context<Hub>) {
    let CardState {
        last_good,
        widgets,
        sink,
        ..
    } = card;
    let Some(last) = last_good else {
        return;
    };
    let mut editors = EditorSync {
        widgets,
        sink,
        window,
        cx,
    };
    editors.retire(&last.body);
    for (ix, component) in last.body.iter().enumerate() {
        match component {
            Component::Markdown(doc) if doc.editable => editors.document(ix, &doc.source),
            Component::Form(form) => editors.form(ix, form.fields.len()),
            _ => {}
        }
    }
}

/// Sends the edits the editors of `card` have not reported yet.
pub fn flush_documents(card: &CardState, cx: &mut App) {
    for editor in card.widgets.documents.values() {
        send_unsent(editor, &card.sink, cx);
    }
}

fn send_unsent(editor: &Entity<TextEditor>, sink: &Sink, cx: &mut App) {
    if let Some(text) = editor.update(cx, |editor, _| editor.take_unsent()) {
        send_text(sink, text);
    }
}

fn send_text(sink: &Sink, text: String) {
    if let Some(sink) = sink {
        sink.send(Command::Event(Event::TextChanged(text)));
    }
}

struct EditorSync<'a, 'cx> {
    widgets: &'a mut Widgets,
    sink: &'a Sink,
    window: &'a mut Window,
    cx: &'a mut Context<'cx, Hub>,
}

impl EditorSync<'_, '_> {
    /// Drops editors no component uses anymore. A dropped editor never fires its debounce,
    /// so its unreported edits are sent first.
    fn retire(&mut self, body: &[Component]) {
        let mut documents = HashSet::new();
        let mut fields = HashSet::new();
        for (ix, component) in body.iter().enumerate() {
            match component {
                Component::Markdown(doc) if doc.editable => {
                    documents.insert(ix);
                }
                Component::Form(form) => fields.extend((0..form.fields.len()).map(|f| (ix, f))),
                _ => {}
            }
        }
        let gone: Vec<usize> = (self.widgets.documents.keys())
            .filter(|ix| !documents.contains(ix))
            .copied()
            .collect();
        for ix in gone {
            if let Some(editor) = self.widgets.documents.remove(&ix) {
                send_unsent(&editor, self.sink, self.cx);
            }
        }
        self.widgets.fields.retain(|key, _| fields.contains(key));
    }

    fn document(&mut self, ix: usize, source: &str) {
        if let Some(editor) = self.widgets.documents.get(&ix) {
            let window = &*self.window;
            editor.update(self.cx, |editor, cx| {
                editor.sync_external(source, window, cx)
            });
            return;
        }
        let init = EditorInit {
            text: source,
            mode: EditorMode::MultiLine,
        };
        let window = &mut *self.window;
        let editor = self.cx.new(|cx| TextEditor::new(init, window, cx));
        let sink = self.sink.clone();
        self.cx
            .subscribe(&editor, move |_, _, event: &EditorEvent, _| {
                let EditorEvent::Changed(text) = event;
                send_text(&sink, text.clone());
            })
            .detach();
        self.widgets.documents.insert(ix, editor);
    }

    fn form(&mut self, ix: usize, fields: usize) {
        for field in 0..fields {
            if self.widgets.fields.contains_key(&(ix, field)) {
                continue;
            }
            let init = EditorInit {
                text: "",
                mode: EditorMode::SingleLine,
            };
            let window = &mut *self.window;
            let editor = self.cx.new(|cx| TextEditor::new(init, window, cx));
            self.widgets.fields.insert((ix, field), editor);
        }
    }
}
