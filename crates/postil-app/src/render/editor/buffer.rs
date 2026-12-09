//! Text buffer with a selection and undo history. Pure: no GPUI.
//! Offsets are byte offsets, always on char boundaries.

use std::ops::Range;
use std::time::Instant;

use super::edit::Edit;
use super::history::{Change, EditKind, History};
use super::motion;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    WordLeft,
    WordRight,
    DocStart,
    DocEnd,
}

pub struct TextBuffer {
    text: String,
    anchor: usize,
    cursor: usize,
    /// Column (in chars) vertical moves aim for, kept across consecutive up/down moves.
    preferred_column: Option<usize>,
    history: History,
    clock: Instant,
}

impl Default for TextBuffer {
    fn default() -> Self {
        Self::new("")
    }
}

impl TextBuffer {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            anchor: text.len(),
            cursor: text.len(),
            preferred_column: None,
            history: History::default(),
            clock: Instant::now(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    pub fn has_selection(&self) -> bool {
        self.anchor != self.cursor
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection()]
    }

    /// The time edits are stamped with, for grouping typing into undo steps.
    pub fn set_clock(&mut self, now: Instant) {
        self.clock = now;
    }

    /// Replaces everything (the host sent new text): the caret is clamped, history is dropped.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
        self.anchor = motion::clamp_boundary(&self.text, self.anchor);
        self.cursor = motion::clamp_boundary(&self.text, self.cursor);
        self.preferred_column = None;
        self.history.clear();
    }

    /// Like `set_text` with the caret moved to the end.
    pub fn reset(&mut self, text: &str) {
        self.set_text(text);
        self.place_cursor(self.text.len());
    }

    pub fn lines(&self) -> impl Iterator<Item = (usize, &str)> {
        let mut start = 0;
        self.text.split('\n').map(move |line| {
            let at = start;
            start += line.len() + 1;
            (at, line)
        })
    }

    pub fn place_cursor(&mut self, at: usize) {
        self.cursor = motion::clamp_boundary(&self.text, at);
        self.anchor = self.cursor;
        self.jumped();
    }

    /// Moves the caret keeping the anchor: the selection grows or shrinks.
    pub fn extend_to(&mut self, at: usize) {
        self.cursor = motion::clamp_boundary(&self.text, at);
        self.jumped();
    }

    pub fn select_range(&mut self, range: Range<usize>) {
        self.anchor = motion::clamp_boundary(&self.text, range.start);
        self.cursor = motion::clamp_boundary(&self.text, range.end);
        self.jumped();
    }

    pub fn select_all(&mut self) {
        self.select_range(0..self.text.len());
    }

    /// Moves the caret; a selection collapses (Left/Right to its edge).
    pub fn move_by(&mut self, motion: Motion) {
        let selection = self.selection();
        let target = match motion {
            Motion::Left if self.has_selection() => selection.start,
            Motion::Right if self.has_selection() => selection.end,
            _ => self.target(motion),
        };
        self.place_cursor(target);
        self.keep_column(motion);
    }

    /// Moves the caret and keeps the anchor.
    pub fn select_by(&mut self, motion: Motion) {
        let target = self.target(motion);
        self.extend_to(target);
        self.keep_column(motion);
    }

    fn keep_column(&mut self, motion: Motion) {
        if !matches!(motion, Motion::Up | Motion::Down) {
            self.preferred_column = None;
        }
    }

    fn jumped(&mut self) {
        self.history.seal();
    }

    fn target(&mut self, motion: Motion) -> usize {
        let (text, at) = (self.text.as_str(), self.cursor);
        match motion {
            Motion::Left => motion::prev_boundary(text, at),
            Motion::Right => motion::next_boundary(text, at),
            Motion::Home => motion::line_start(text, at),
            Motion::End => motion::line_end(text, at),
            Motion::WordLeft => motion::word_left(text, at),
            Motion::WordRight => motion::word_right(text, at),
            Motion::DocStart => 0,
            Motion::DocEnd => text.len(),
            Motion::Up => self.vertical(-1),
            Motion::Down => self.vertical(1),
        }
    }

    /// One line up or down keeping the preferred column; the first and last line go to the ends.
    fn vertical(&mut self, direction: i32) -> usize {
        let text = self.text.as_str();
        let start = motion::line_start(text, self.cursor);
        let column = *self
            .preferred_column
            .get_or_insert_with(|| motion::column(text, self.cursor));
        if direction < 0 {
            if start == 0 {
                return 0;
            }
            return motion::offset_at_column(text, motion::line_start(text, start - 1), column);
        }
        let end = motion::line_end(text, self.cursor);
        if end == text.len() {
            return end;
        }
        motion::offset_at_column(text, end + 1, column)
    }

    /// Typed text replaces the selection.
    pub fn insert(&mut self, value: &str) -> bool {
        let kind = if self.has_selection() || value.contains('\n') {
            EditKind::Other
        } else {
            EditKind::Insert
        };
        self.change(self.selection(), value, kind)
    }

    /// Paste and other whole-step insertions: never merged with typing.
    pub fn replace_selection(&mut self, value: &str) -> bool {
        self.change(self.selection(), value, EditKind::Other)
    }

    pub fn backspace(&mut self) -> bool {
        if self.has_selection() {
            return self.change(self.selection(), "", EditKind::Other);
        }
        let previous = motion::prev_boundary(&self.text, self.cursor);
        self.change(previous..self.cursor, "", EditKind::Backspace)
    }

    pub fn delete(&mut self) -> bool {
        if self.has_selection() {
            return self.change(self.selection(), "", EditKind::Other);
        }
        let next = motion::next_boundary(&self.text, self.cursor);
        self.change(self.cursor..next, "", EditKind::Delete)
    }

    /// Removes the selection and returns it; `None` without a selection.
    pub fn cut(&mut self) -> Option<String> {
        let selected = self
            .has_selection()
            .then(|| self.selected_text().to_string())?;
        self.change(self.selection(), "", EditKind::Other);
        Some(selected)
    }

    pub fn apply(&mut self, edit: Edit) -> bool {
        let Edit {
            range,
            insert,
            select,
        } = edit;
        let changed = self.change(range, &insert, EditKind::Other);
        self.select_range(select);
        self.history.seal();
        changed
    }

    fn change(&mut self, range: Range<usize>, insert: &str, kind: EditKind) -> bool {
        if range.is_empty() && insert.is_empty() {
            return false;
        }
        let before = (self.anchor, self.cursor);
        let removed = self.text[range.clone()].to_string();
        self.text.replace_range(range.clone(), insert);
        self.cursor = range.start + insert.len();
        self.anchor = self.cursor;
        self.preferred_column = None;
        let change = Change {
            at: range.start,
            removed,
            inserted: insert.to_string(),
            before,
            after: (self.anchor, self.cursor),
        };
        self.history.record(change, kind, self.clock);
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(change) = self.history.undo() else {
            return false;
        };
        let end = change.at + change.inserted.len();
        self.text.replace_range(change.at..end, &change.removed);
        (self.anchor, self.cursor) = change.before;
        self.preferred_column = None;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(change) = self.history.redo() else {
            return false;
        };
        let end = change.at + change.removed.len();
        self.text.replace_range(change.at..end, &change.inserted);
        (self.anchor, self.cursor) = change.after;
        self.preferred_column = None;
        true
    }
}
