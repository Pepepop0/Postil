//! The text of a single-line field with its selection and IME composition. Pure: no gpui.
//! Offsets are UTF-8 byte offsets on grapheme boundaries, except where named `utf16`.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// What a masked field shows for each grapheme.
pub const MASK: char = '\u{2022}';

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Line {
    text: String,
    selection: Range<usize>,
    /// The cursor is at the start of the selection (it was extended to the left).
    reversed: bool,
    marked: Option<Range<usize>>,
}

impl Line {
    /// A line with `text` and the cursor at its end.
    pub fn new(text: &str) -> Self {
        Self {
            text: text.to_string(),
            selection: text.len()..text.len(),
            ..Self::default()
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn selection(&self) -> Range<usize> {
        self.selection.clone()
    }

    pub fn marked(&self) -> Option<Range<usize>> {
        self.marked.clone()
    }

    pub fn reversed(&self) -> bool {
        self.reversed
    }

    pub fn cursor(&self) -> usize {
        match self.reversed {
            true => self.selection.start,
            false => self.selection.end,
        }
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection.clone()]
    }

    /// Replaces everything; the cursor goes to the end.
    pub fn set_text(&mut self, text: &str) {
        *self = Self::new(text);
    }

    pub fn move_to(&mut self, offset: usize) {
        self.selection = offset..offset;
        self.reversed = false;
    }

    /// Extends the selection so the cursor is at `offset`; the other end stays.
    pub fn select_to(&mut self, offset: usize) {
        match self.reversed {
            true => self.selection.start = offset,
            false => self.selection.end = offset,
        }
        if self.selection.end < self.selection.start {
            self.reversed = !self.reversed;
            self.selection = self.selection.end..self.selection.start;
        }
    }

    pub fn select_all(&mut self) {
        self.selection = 0..self.text.len();
        self.reversed = false;
    }

    pub fn move_left(&mut self) {
        let target = match self.selection.is_empty() {
            true => self.previous(self.cursor()),
            false => self.selection.start,
        };
        self.move_to(target);
    }

    pub fn move_right(&mut self) {
        let target = match self.selection.is_empty() {
            true => self.next(self.cursor()),
            false => self.selection.end,
        };
        self.move_to(target);
    }

    pub fn select_left(&mut self) {
        self.select_to(self.previous(self.cursor()));
    }

    pub fn select_right(&mut self) {
        self.select_to(self.next(self.cursor()));
    }

    pub fn home(&mut self) {
        self.move_to(0);
    }

    pub fn end(&mut self) {
        self.move_to(self.text.len());
    }

    pub fn select_home(&mut self) {
        self.select_to(0);
    }

    pub fn select_end(&mut self) {
        self.select_to(self.text.len());
    }

    /// Deletes the selection, or the grapheme before the cursor. False when nothing changed.
    pub fn delete_backward(&mut self) -> bool {
        if self.selection.is_empty() {
            self.select_to(self.previous(self.cursor()));
        }
        self.delete_selection()
    }

    /// Deletes the selection, or the grapheme after the cursor. False when nothing changed.
    pub fn delete_forward(&mut self) -> bool {
        if self.selection.is_empty() {
            self.select_to(self.next(self.cursor()));
        }
        self.delete_selection()
    }

    fn delete_selection(&mut self) -> bool {
        if self.selection.is_empty() {
            return false;
        }
        self.insert(None, "");
        true
    }

    /// Replaces `range` (default: the composition, else the selection) with `new_text` and puts
    /// the cursor after it.
    pub fn insert(&mut self, range: Option<Range<usize>>, new_text: &str) {
        let range = self.target_range(range);
        self.text.replace_range(range.clone(), new_text);
        let cursor = range.start + new_text.len();
        self.selection = cursor..cursor;
        self.reversed = false;
        self.marked = None;
    }

    /// IME composition: replaces the range like [`Line::insert`] but keeps `new_text` marked.
    /// `selected_utf16` is the selection inside `new_text`; `None` puts the cursor after it.
    pub fn replace_and_mark(
        &mut self,
        range: Option<Range<usize>>,
        new_text: &str,
        selected_utf16: Option<Range<usize>>,
    ) {
        let range = self.target_range(range);
        self.text.replace_range(range.clone(), new_text);
        self.marked = (!new_text.is_empty()).then(|| range.start..range.start + new_text.len());
        self.reversed = false;
        let end = range.start + new_text.len();
        self.selection = match selected_utf16 {
            Some(inner) => inside(&self.text, range.start..end, &inner),
            None => end..end,
        };
    }

    pub fn unmark(&mut self) {
        self.marked = None;
    }

    pub fn set_selection_utf16(&mut self, range: Range<usize>) {
        self.selection = self.range_from_utf16(&range);
        self.reversed = false;
    }

    fn target_range(&self, range: Option<Range<usize>>) -> Range<usize> {
        range
            .or_else(|| self.marked.clone())
            .unwrap_or_else(|| self.selection.clone())
    }

    pub fn previous(&self, offset: usize) -> usize {
        let starts = self.text.grapheme_indices(true).map(|(start, _)| start);
        starts.rev().find(|start| *start < offset).unwrap_or(0)
    }

    pub fn next(&self, offset: usize) -> usize {
        let mut starts = self.text.grapheme_indices(true).map(|(start, _)| start);
        starts
            .find(|start| *start > offset)
            .unwrap_or(self.text.len())
    }

    pub fn offset_to_utf16(&self, offset: usize) -> usize {
        self.text[..offset.min(self.text.len())]
            .encode_utf16()
            .count()
    }

    pub fn offset_from_utf16(&self, utf16: usize) -> usize {
        let mut seen = 0;
        for (offset, ch) in self.text.char_indices() {
            if seen >= utf16 {
                return offset;
            }
            seen += ch.len_utf16();
        }
        self.text.len()
    }

    pub fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    pub fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    pub fn utf16_len(&self) -> usize {
        self.text.encode_utf16().count()
    }

    /// What is drawn: the text, or one [`MASK`] per grapheme.
    pub fn display(&self, masked: bool) -> String {
        match masked {
            true => self.text.graphemes(true).map(|_| MASK).collect(),
            false => self.text.clone(),
        }
    }

    /// The offset in the displayed string of the text offset `offset`.
    pub fn display_offset(&self, offset: usize, masked: bool) -> usize {
        match masked {
            true => self.text[..offset].graphemes(true).count() * MASK.len_utf8(),
            false => offset,
        }
    }

    /// The text offset of the offset `shown` in the displayed string.
    pub fn text_offset(&self, shown: usize, masked: bool) -> usize {
        if !masked {
            return shown;
        }
        let graphemes = shown / MASK.len_utf8();
        let mut starts = self.text.grapheme_indices(true).map(|(start, _)| start);
        starts.nth(graphemes).unwrap_or(self.text.len())
    }
}

/// `inner` (UTF-16 offsets relative to `outer.start`) as byte offsets in `text`, clamped to `outer`.
fn inside(text: &str, outer: Range<usize>, inner: &Range<usize>) -> Range<usize> {
    let shifted = |utf16: usize| {
        let mut seen = 0;
        for (offset, ch) in text[outer.clone()].char_indices() {
            if seen >= utf16 {
                return outer.start + offset;
            }
            seen += ch.len_utf16();
        }
        outer.end
    };
    shifted(inner.start)..shifted(inner.end)
}

#[cfg(test)]
mod tests;
