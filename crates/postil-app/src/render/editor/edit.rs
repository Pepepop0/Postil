//! A text replacement computed by the pure editing helpers and applied by the buffer.

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edit {
    pub range: Range<usize>,
    pub insert: String,
    /// Selection after the edit, as offsets into the new text: anchor first, caret last.
    pub select: Range<usize>,
}

impl Edit {
    pub fn caret_at(range: Range<usize>, insert: String, caret: usize) -> Self {
        Self {
            range,
            insert,
            select: caret..caret,
        }
    }
}
