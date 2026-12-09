//! Offset arithmetic over a text: char boundaries, lines, columns and words.
//! Every offset is a byte offset on a char boundary.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Word,
    Space,
    Other,
}

fn class(c: char) -> Class {
    if c.is_alphanumeric() || c == '_' {
        Class::Word
    } else if c.is_whitespace() {
        Class::Space
    } else {
        Class::Other
    }
}

pub fn prev_boundary(text: &str, at: usize) -> usize {
    text[..at]
        .char_indices()
        .next_back()
        .map_or(0, |(offset, _)| offset)
}

pub fn next_boundary(text: &str, at: usize) -> usize {
    text[at..].chars().next().map_or(at, |c| at + c.len_utf8())
}

/// The closest char boundary at or before `at`, with `at` capped to the text length.
pub fn clamp_boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

pub fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |i| i + 1)
}

pub fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |i| at + i)
}

/// Chars between the start of the line and `at`.
pub fn column(text: &str, at: usize) -> usize {
    text[line_start(text, at)..at].chars().count()
}

/// The offset of char `column` of the line starting at `start`, or the line end.
pub fn offset_at_column(text: &str, start: usize, column: usize) -> usize {
    let line = &text[start..line_end(text, start)];
    let within = line
        .char_indices()
        .nth(column)
        .map_or(line.len(), |(offset, _)| offset);
    start + within
}

pub fn word_left(text: &str, at: usize) -> usize {
    if at > 0 && line_start(text, at) == at {
        return at - 1;
    }
    let mut pos = at;
    let before = |pos: usize| text[..pos].chars().next_back();
    while let Some(c) = before(pos).filter(|c| *c != '\n' && class(*c) != Class::Word) {
        pos -= c.len_utf8();
    }
    while let Some(c) = before(pos).filter(|c| class(*c) == Class::Word) {
        pos -= c.len_utf8();
    }
    pos
}

pub fn word_right(text: &str, at: usize) -> usize {
    if at < text.len() && line_end(text, at) == at {
        return at + 1;
    }
    let mut pos = at;
    let after = |pos: usize| text[pos..].chars().next();
    while let Some(c) = after(pos).filter(|c| *c != '\n' && class(*c) != Class::Word) {
        pos += c.len_utf8();
    }
    while let Some(c) = after(pos).filter(|c| class(*c) == Class::Word) {
        pos += c.len_utf8();
    }
    pos
}

/// The word, or run of spaces or symbols, around `at`; empty on an empty line.
pub fn word_range(text: &str, at: usize) -> Range<usize> {
    let sides = |pos: usize| {
        let after = text[pos..].chars().next().filter(|c| *c != '\n');
        let before = text[..pos].chars().next_back().filter(|c| *c != '\n');
        (before, after)
    };
    let (before, after) = sides(at);
    let wanted = match (before.map(class), after.map(class)) {
        (Some(Class::Word), Some(c)) if c != Class::Word => Class::Word,
        (_, Some(c)) => c,
        (Some(c), None) => c,
        (None, None) => return at..at,
    };
    let mut start = at;
    while let Some(c) = sides(start).0.filter(|c| class(*c) == wanted) {
        start -= c.len_utf8();
    }
    let mut end = at;
    while let Some(c) = sides(end).1.filter(|c| class(*c) == wanted) {
        end += c.len_utf8();
    }
    start..end
}
