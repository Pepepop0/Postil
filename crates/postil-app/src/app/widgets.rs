//! Keeps the editors of a card in step with the components the extension returned.

use std::collections::HashSet;
use std::rc::Rc;

use gpui::{App, AppContext, Context, Entity, Window};
use postil_host::{Command, Component, Event, MarkdownDoc};

use super::card::{CardState, all_components};
use super::hub::Hub;
use crate::render::{
    CommandSink, EditorEvent, EditorInit, EditorLook, EditorMode, ImageStore, TextEditor, Widgets,
};

type Sink = Option<Rc<dyn CommandSink>>;

pub fn sync(card: &mut CardState, window: &mut Window, cx: &mut Context<Hub>) {
    let CardState {
        last_good,
        widgets,
        sink,
        files,
        ..
    } = card;
    let Some(last) = last_good else {
        return;
    };
    if widgets.images.is_none() {
        let reader = files.clone().map(|files| ImageStore::new(Rc::new(files)));
        widgets.images = reader;
    }
    let mut editors = EditorSync {
        widgets,
        sink,
        window,
        cx,
    };
    editors.retire(all_components(last));
    for (ix, component) in all_components(last).enumerate() {
        match component {
            Component::Markdown(doc) if doc.editable => editors.document(ix, doc),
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
    send(sink, Event::TextChanged(text));
}

fn send(sink: &Sink, event: Event) {
    if let Some(sink) = sink {
        sink.send(Command::Event(event));
    }
}

/// The document editor events the extension hears about.
fn host_event(event: &EditorEvent) -> Option<Event> {
    match event {
        EditorEvent::Changed(text) => Some(Event::TextChanged(text.clone())),
        EditorEvent::Action(action) => Some(Event::Action(action.clone())),
        EditorEvent::AssetPasted(asset) => Some(Event::AssetPasted(asset.clone())),
        EditorEvent::Edited(_) | EditorEvent::Submitted(_) => None,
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
    fn retire<'c>(&mut self, components: impl Iterator<Item = &'c Component>) {
        let mut documents = HashSet::new();
        let mut fields = HashSet::new();
        for (ix, component) in components.enumerate() {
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

    fn document(&mut self, ix: usize, doc: &MarkdownDoc) {
        let images = doc.images.then(|| self.widgets.images.clone()).flatten();
        if let Some(editor) = self.widgets.documents.get(&ix) {
            editor.update(self.cx, |editor, cx| {
                editor.set_document_options(doc.toggle_action.clone(), images);
                editor.sync_external(&doc.source, cx)
            });
            return;
        }
        let init = EditorInit {
            text: &doc.source,
            mode: EditorMode::MultiLine,
            look: EditorLook::Document,
            toggle_action: doc.toggle_action.clone(),
            images,
            ..EditorInit::default()
        };
        let window = &mut *self.window;
        let editor = self.cx.new(|cx| TextEditor::new(init, window, cx));
        let sink = self.sink.clone();
        self.cx
            .subscribe(&editor, move |_, _, event: &EditorEvent, _| {
                if let Some(event) = host_event(event) {
                    send(&sink, event);
                }
            })
            .detach();
        self.widgets.documents.insert(ix, editor);
    }

    fn form(&mut self, ix: usize, fields: usize) {
        for field in 0..fields {
            if self.widgets.fields.contains_key(&(ix, field)) {
                continue;
            }
            let init = EditorInit::default();
            let window = &mut *self.window;
            let editor = self.cx.new(|cx| TextEditor::new(init, window, cx));
            self.widgets.fields.insert((ix, field), editor);
        }
    }
}
