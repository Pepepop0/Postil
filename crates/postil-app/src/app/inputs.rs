//! Keeps the `Input` components of a card backed by editors that follow the host-owned-text rule.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{AppContext, Context, Entity, Focusable, Window};
use postil_host::{Command, Component, Event, Field, InputSpec};

use super::card::{CardState, all_components};
use super::hub::Hub;
use crate::render::{
    CommandSink, EditorEvent, EditorInit, EditorMode, InputHistory, InputState, TextEditor,
    look_for,
};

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
    let specs: HashMap<usize, &InputSpec> = all_components(last)
        .enumerate()
        .filter_map(|(ix, component)| match component {
            Component::Input(spec) => Some((ix, spec)),
            _ => None,
        })
        .collect();
    widgets
        .inputs
        .retain(|ix, state| specs.get(ix).is_some_and(|spec| spec.id == state.id));
    let mut inputs = InputSync {
        inputs: &mut widgets.inputs,
        sink,
        window,
        cx,
    };
    for (ix, spec) in specs {
        inputs.upsert(ix, spec);
    }
}

struct InputSync<'a, 'cx> {
    inputs: &'a mut HashMap<usize, InputState>,
    sink: &'a Sink,
    window: &'a mut Window,
    cx: &'a mut Context<'cx, Hub>,
}

impl InputSync<'_, '_> {
    fn upsert(&mut self, ix: usize, spec: &InputSpec) {
        let Some(state) = self.inputs.get_mut(&ix) else {
            let state = self.create(spec);
            self.inputs.insert(ix, state);
            return;
        };
        apply_host_value(state, spec, self.cx);
        let flipped = spec.autofocus && !state.autofocus;
        state.autofocus = spec.autofocus;
        if flipped {
            let focus = state.editor.focus_handle(self.cx);
            self.window.focus(&focus, self.cx);
        }
    }

    fn create(&mut self, spec: &InputSpec) -> InputState {
        let init = EditorInit {
            text: &spec.value,
            mode: EditorMode::SingleLine,
            placeholder: &spec.placeholder,
            look: look_for(spec.style),
            ..Default::default()
        };
        let window = &mut *self.window;
        let editor = self.cx.new(|cx| TextEditor::new(init, window, cx));
        let history = Rc::new(RefCell::new(InputHistory::new(&spec.value)));
        let forward = Forward {
            id: &spec.id,
            sink: self.sink,
            history: &history,
        };
        forward_events(&editor, forward, self.cx);
        if spec.autofocus {
            let focus = editor.focus_handle(self.cx);
            self.window.focus(&focus, self.cx);
        }
        InputState {
            id: spec.id.clone(),
            editor,
            history,
            autofocus: spec.autofocus,
        }
    }
}

/// The extension's value replaces the text only when it is not an echo of what the host sent.
fn apply_host_value(state: &InputState, spec: &InputSpec, cx: &mut Context<Hub>) {
    if state.history.borrow_mut().observe_update(&spec.value) {
        state
            .editor
            .update(cx, |editor, cx| editor.replace_text(&spec.value, cx));
    }
}

struct Forward<'a> {
    id: &'a str,
    sink: &'a Sink,
    history: &'a Rc<RefCell<InputHistory>>,
}

/// Every edit is sent at once and remembered, so its echo is not mistaken for a new value.
fn forward_events(editor: &Entity<TextEditor>, forward: Forward, cx: &mut Context<Hub>) {
    let id = forward.id.to_string();
    let (sink, record) = (forward.sink.clone(), forward.history.clone());
    cx.subscribe(editor, move |_, _, event: &EditorEvent, _| {
        let Some(sink) = &sink else {
            return;
        };
        match event {
            EditorEvent::Edited(text) => {
                record.borrow_mut().record_sent(text);
                send(sink, Event::InputChanged(field(&id, text)));
            }
            EditorEvent::Submitted(text) => send(sink, Event::InputSubmitted(field(&id, text))),
            _ => {}
        }
    })
    .detach();
}

fn field(id: &str, value: &str) -> Field {
    Field {
        name: id.to_string(),
        value: value.to_string(),
    }
}

fn send(sink: &Rc<dyn CommandSink>, event: Event) {
    sink.send(Command::Event(event));
}
