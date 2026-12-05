//! Single-note extension: one markdown note stored in `note.md`.

use std::cell::RefCell;

use postil_sdk::{Card, Event, Guest, export, host};

mod view;

const NOTE_FILE: &str = "note.md";

#[derive(Default)]
struct State {
    source: String,
    editing: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

struct Notes;

fn load() -> Result<String, String> {
    let data = host::storage_read(NOTE_FILE)?;
    data.map_or(Ok(String::new()), |bytes| {
        String::from_utf8(bytes).map_err(|error| format!("note.md is not valid UTF-8: {error}"))
    })
}

fn handle(state: &mut State, event: Event) -> Result<(), String> {
    match event {
        Event::Init(_) => state.source = load()?,
        Event::Action(id) if id == view::TOGGLE_EDIT => state.editing = !state.editing,
        Event::TextChanged(text) => {
            host::storage_write(NOTE_FILE, text.as_bytes())?;
            state.source = text;
        }
        _ => {}
    }
    Ok(())
}

impl Guest for Notes {
    fn update(event: Event) -> Result<Card, String> {
        STATE.with(|state| {
            let mut state = state.borrow_mut();
            handle(&mut state, event)?;
            Ok(view::card(&state.source, state.editing))
        })
    }
}

export!(Notes);
