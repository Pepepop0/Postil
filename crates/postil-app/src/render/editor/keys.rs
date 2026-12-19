//! Keyboard handling. A key the editor uses stops propagating; anything else (Escape,
//! Alt combinations, function keys, unknown Ctrl combinations) reaches the card shortcuts.

use gpui::{Context, KeyDownEvent, Keystroke, Window};

use super::buffer::{Motion, TextBuffer};
use super::commands::Format;
use super::table_nav::Step;
use super::view::{EditorEvent, EditorMode, TextEditor};

impl TextEditor {
    pub(super) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = &event.keystroke;
        let mods = &key.modifiers;
        let used = if mods.alt {
            false
        } else if mods.control || mods.platform {
            self.command_key(key, cx)
        } else {
            self.plain_key(key, cx)
        };
        if used {
            cx.stop_propagation();
        }
    }

    fn multi(&self) -> bool {
        self.mode == EditorMode::MultiLine
    }

    fn command_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> bool {
        let shift = key.modifiers.shift;
        let document = self.is_document();
        match key.key.as_str() {
            "a" => self.navigate(cx, TextBuffer::select_all),
            "c" if shift && document => self.apply_format(Format::Code, cx),
            "c" => self.copy(cx),
            "x" if shift && document => self.apply_format(Format::Strike, cx),
            "x" => self.cut(cx),
            "v" => self.paste(cx),
            "z" if shift => self.redo(cx),
            "z" => self.undo(cx),
            "y" => self.redo(cx),
            "b" if document => self.apply_format(Format::Bold, cx),
            "i" if document => self.apply_format(Format::Italic, cx),
            "k" if document => self.apply_format(Format::Link, cx),
            "1" if document => self.apply_format(Format::SetHeading(1), cx),
            "2" if document => self.apply_format(Format::SetHeading(2), cx),
            "3" if document => self.apply_format(Format::SetHeading(3), cx),
            "e" if document => return self.toggle(cx),
            "enter" if document => self.toggle_checkbox(cx),
            "left" => self.go(Motion::WordLeft, key, cx),
            "right" => self.go(Motion::WordRight, key, cx),
            "home" if self.multi() => self.go(Motion::DocStart, key, cx),
            "end" if self.multi() => self.go(Motion::DocEnd, key, cx),
            "home" => self.go(Motion::Home, key, cx),
            "end" => self.go(Motion::End, key, cx),
            _ => return false,
        }
        true
    }

    fn plain_key(&mut self, key: &Keystroke, cx: &mut Context<Self>) -> bool {
        let shift = key.modifiers.shift;
        match key.key.as_str() {
            "backspace" => self.edit(cx, TextBuffer::backspace),
            "delete" => self.edit(cx, TextBuffer::delete),
            "enter" if self.multi() => self.enter(cx),
            "enter" => cx.emit(EditorEvent::Submitted(self.buffer.text().to_string())),
            "tab" if self.multi() => self.tab(if shift { Step::Previous } else { Step::Next }, cx),
            "left" => self.go(Motion::Left, key, cx),
            "right" => self.go(Motion::Right, key, cx),
            "home" => self.go(Motion::Home, key, cx),
            "end" => self.go(Motion::End, key, cx),
            "up" if self.multi() => self.go(Motion::Up, key, cx),
            "down" if self.multi() => self.go(Motion::Down, key, cx),
            _ => return self.type_text(key.key_char.as_deref(), cx),
        }
        true
    }

    /// Moves the caret; with Shift held the selection grows instead.
    fn go(&mut self, motion: Motion, key: &Keystroke, cx: &mut Context<Self>) {
        if key.modifiers.shift {
            self.navigate(cx, |buffer| buffer.select_by(motion));
        } else {
            self.navigate(cx, |buffer| buffer.move_by(motion));
        }
    }

    /// Whether the key produced text.
    fn type_text(&mut self, typed: Option<&str>, cx: &mut Context<Self>) -> bool {
        let Some(typed) = typed.filter(|t| !t.is_empty() && !t.chars().any(char::is_control))
        else {
            return false;
        };
        self.edit(cx, |buffer| buffer.insert(typed));
        true
    }
}
