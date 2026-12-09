//! Undo and redo stacks. Consecutive typing, backspacing or deleting is merged into one step.

use std::time::{Duration, Instant};

/// Idle time after which the next edit starts a new undo step.
pub const GROUP_PAUSE: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    Insert,
    Backspace,
    Delete,
    /// Never merged: paste, formatting, newline, replacing a selection.
    Other,
}

/// Anchor and caret.
pub type Caret = (usize, usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub at: usize,
    pub removed: String,
    pub inserted: String,
    pub before: Caret,
    pub after: Caret,
}

struct Group {
    change: Change,
    kind: EditKind,
    time: Instant,
}

#[derive(Default)]
pub struct History {
    undo: Vec<Group>,
    redo: Vec<Change>,
    sealed: bool,
}

impl History {
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.sealed = false;
    }

    /// The next edit starts a new step (caret jumps, undo, redo).
    pub fn seal(&mut self) {
        self.sealed = true;
    }

    pub fn record(&mut self, change: Change, kind: EditKind, now: Instant) {
        self.redo.clear();
        let merged = !self.sealed
            && self
                .undo
                .last_mut()
                .is_some_and(|g| g.merge(&change, kind, now));
        if !merged {
            self.undo.push(Group {
                change,
                kind,
                time: now,
            });
        }
        self.sealed = kind == EditKind::Other;
    }

    pub fn undo(&mut self) -> Option<Change> {
        let group = self.undo.pop()?;
        self.redo.push(group.change.clone());
        self.sealed = true;
        Some(group.change)
    }

    pub fn redo(&mut self) -> Option<Change> {
        let change = self.redo.pop()?;
        self.undo.push(Group {
            change: change.clone(),
            kind: EditKind::Other,
            time: Instant::now(),
        });
        self.sealed = true;
        Some(change)
    }
}

impl Group {
    fn merge(&mut self, next: &Change, kind: EditKind, now: Instant) -> bool {
        let fresh = now.saturating_duration_since(self.time) <= GROUP_PAUSE;
        if !fresh || kind != self.kind {
            return false;
        }
        let last = &mut self.change;
        let joined = match kind {
            EditKind::Insert if next.at == last.at + last.inserted.len() => {
                last.inserted.push_str(&next.inserted);
                true
            }
            EditKind::Backspace if next.at + next.removed.len() == last.at => {
                last.at = next.at;
                last.removed.insert_str(0, &next.removed);
                true
            }
            EditKind::Delete if next.at == last.at => {
                last.removed.push_str(&next.removed);
                true
            }
            _ => false,
        };
        if joined {
            last.after = next.after;
            self.time = now;
        }
        joined
    }
}
