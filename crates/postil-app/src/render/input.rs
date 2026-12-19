//! The `Input` component: a single-line field whose text the host owns while the user types.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, Entity, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};
use postil_host::{Event, Field, InputSpec, InputStyle};

use super::components::BodyCtx;
use super::editor::{EditorLook, TextEditor};
use crate::theme;

const HISTORY_LIMIT: usize = 32;

/// Values the host sent to the extension and the extension has not answered yet.
/// An update carrying one of them is an echo; any other value is the extension's own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputHistory(Vec<String>);

impl InputHistory {
    pub fn new(initial: &str) -> Self {
        Self(vec![initial.to_string()])
    }

    pub fn record_sent(&mut self, value: &str) {
        self.0.push(value.to_string());
        if self.0.len() > HISTORY_LIMIT {
            self.0.remove(0);
        }
    }

    /// True when `value` came from the extension and must replace the text. An echo of a value
    /// already sent only acknowledges everything sent before it.
    pub fn observe_update(&mut self, value: &str) -> bool {
        if let Some(pos) = self.0.iter().rposition(|sent| sent == value) {
            self.0.drain(..pos);
            return false;
        }
        self.0 = vec![value.to_string()];
        true
    }
}

pub struct InputState {
    pub id: String,
    pub editor: Entity<TextEditor>,
    pub history: Rc<RefCell<InputHistory>>,
    /// The `autofocus` of the last card, to tell a flip to true from a card that keeps it.
    pub autofocus: bool,
}

pub fn look_for(style: InputStyle) -> EditorLook {
    match style {
        InputStyle::Normal => EditorLook::Field,
        InputStyle::Title => EditorLook::Title,
        InputStyle::Search => EditorLook::Search,
    }
}

pub fn input_view(ix: usize, spec: &InputSpec, ctx: &BodyCtx) -> AnyElement {
    let Some(state) = ctx.widgets.inputs.get(&ix) else {
        return div().into_any_element();
    };
    let editor = div().flex_1().min_w(px(0.0)).child(state.editor.clone());
    match spec.style {
        InputStyle::Title => title_box(editor),
        InputStyle::Normal => field_box(div().w_full().child(editor)),
        InputStyle::Search => field_box(search_row(ix, state, editor, ctx)),
    }
}

fn title_box(editor: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .w_full()
        .h(px(theme::EDITOR_TEXT_SIZE * 3.3))
        .child(editor)
        .into_any_element()
}

fn field_box(content: impl IntoElement) -> AnyElement {
    div()
        .flex()
        .items_center()
        .w_full()
        .h(px(theme::TEXT_SIZE * 2.4))
        .px(px(6.0))
        .rounded(px(theme::RADIUS_CONTROL))
        .bg(theme::input_background())
        .child(content)
        .into_any_element()
}

fn search_row(ix: usize, state: &InputState, editor: impl IntoElement, ctx: &BodyCtx) -> gpui::Div {
    let prefix = div()
        .px(px(4.0))
        .text_color(theme::faint())
        .child(theme::SEARCH_PREFIX);
    let row = div()
        .flex()
        .items_center()
        .w_full()
        .child(prefix)
        .child(editor);
    if state.editor.read(ctx.app).text().is_empty() {
        return row;
    }
    row.child(clear_button(ix, state, ctx))
}

fn clear_button(ix: usize, state: &InputState, ctx: &BodyCtx) -> impl IntoElement {
    let (editor, history, id) = (
        state.editor.clone(),
        state.history.clone(),
        state.id.clone(),
    );
    let send = ctx.sender();
    div()
        .id(("clear-input", ix))
        .px(px(6.0))
        .text_color(theme::faint())
        .cursor_pointer()
        .hover(|style| style.text_color(theme::text()))
        .on_click(move |_, _, cx| {
            editor.update(cx, |editor, cx| editor.replace_text("", cx));
            history.borrow_mut().record_sent("");
            let cleared = Field {
                name: id.clone(),
                value: String::new(),
            };
            send(Event::InputChanged(cleared), cx);
        })
        .child(theme::CLEAR_GLYPH)
}
