//! Markdown formatting commands as pure functions: text and selection in, `Edit` out.

use std::ops::Range;

use super::edit::Edit;
use super::motion::{line_end, line_start};
use super::prefix::{self, Marker, Prefix};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineFormat {
    Bullet,
    Checkbox,
    Quote,
}

/// Wraps the selection in `marker`, or unwraps it when it is already wrapped. An empty
/// selection inserts the pair and puts the caret between the markers.
pub fn wrap(text: &str, sel: Range<usize>, marker: &str) -> Edit {
    let width = marker.len();
    let selected = &text[sel.clone()];
    let (before, after) = (&text[..sel.start], &text[sel.end..]);
    if before.ends_with(marker)
        && after.starts_with(marker)
        && balanced(
            marker,
            trailing_run(before, marker),
            leading_run(after, marker),
        )
    {
        return Edit {
            range: sel.start - width..sel.end + width,
            insert: selected.to_string(),
            select: sel.start - width..sel.end - width,
        };
    }
    if let Some(inner) = unwrap_inside(selected, marker) {
        return Edit {
            range: sel.clone(),
            insert: inner.to_string(),
            select: sel.start..sel.start + inner.len(),
        };
    }
    Edit {
        range: sel.clone(),
        insert: format!("{marker}{selected}{marker}"),
        select: sel.start + width..sel.end + width,
    }
}

fn unwrap_inside<'a>(selected: &'a str, marker: &str) -> Option<&'a str> {
    let inner = selected.strip_prefix(marker)?.strip_suffix(marker)?;
    let odd = balanced(
        marker,
        trailing_run(selected, marker),
        leading_run(selected, marker),
    );
    (!inner.is_empty() && odd).then_some(inner)
}

fn leading_run(text: &str, marker: &str) -> usize {
    let Some(c) = marker.chars().next() else {
        return 0;
    };
    text.chars().take_while(|x| *x == c).count()
}

fn trailing_run(text: &str, marker: &str) -> usize {
    let Some(c) = marker.chars().next() else {
        return 0;
    };
    text.chars().rev().take_while(|x| *x == c).count()
}

/// Single `*` or `_` markers only count when both runs are odd (so `**x**` is not italic).
fn balanced(marker: &str, trailing: usize, leading: usize) -> bool {
    if marker != "*" && marker != "_" {
        return true;
    }
    trailing % 2 == 1 && leading % 2 == 1
}

/// `[selection]()` with the caret in the parentheses; `[]()` with the caret in the brackets.
pub fn link(text: &str, sel: Range<usize>) -> Edit {
    let selected = &text[sel.clone()];
    let insert = format!("[{selected}]()");
    let caret = if selected.is_empty() {
        sel.start + 1
    } else {
        sel.start + insert.len() - 1
    };
    Edit::caret_at(sel, insert, caret)
}

struct Rewrite {
    text: String,
    old_prefix: usize,
    new_prefix: usize,
}

/// Rebuilds every line the selection touches, keeping the selection on the same content.
fn rewrite_lines(text: &str, sel: Range<usize>, rewrite: impl Fn(&str) -> Rewrite) -> Edit {
    let start = line_start(text, sel.start);
    let anchor = if sel.end > sel.start && line_start(text, sel.end) == sel.end {
        sel.end - 1
    } else {
        sel.end
    };
    let end = line_end(text, anchor);
    let mut out = String::new();
    let mut shifts = Vec::new();
    for line in text[start..end].split('\n') {
        let rebuilt = rewrite(line);
        let old_start = start + shifts.iter().map(|s: &Shift| s.old_len + 1).sum::<usize>();
        shifts.push(Shift {
            old_start,
            old_len: line.len(),
            new_start: start + out.len(),
            old_prefix: rebuilt.old_prefix,
            new_prefix: rebuilt.new_prefix,
        });
        out.push_str(&rebuilt.text);
        out.push('\n');
    }
    out.pop();
    let map = |pos: usize| {
        shifts
            .iter()
            .find(|s| pos <= s.old_start + s.old_len)
            .map_or(pos, |s| s.map(pos))
    };
    Edit {
        range: start..end,
        insert: out,
        select: map(sel.start)..map(sel.end),
    }
}

struct Shift {
    old_start: usize,
    old_len: usize,
    new_start: usize,
    old_prefix: usize,
    new_prefix: usize,
}

impl Shift {
    fn map(&self, pos: usize) -> usize {
        let offset = pos - self.old_start;
        let moved = if offset >= self.old_prefix {
            offset - self.old_prefix + self.new_prefix
        } else {
            offset.min(self.new_prefix)
        };
        self.new_start + moved
    }
}

pub fn toggle_lines(text: &str, sel: Range<usize>, format: LineFormat) -> Edit {
    let start = line_start(text, sel.start);
    let all = text[start..line_end(text, sel.end)]
        .split('\n')
        .all(|line| has_format(&prefix::parse(line), format));
    rewrite_lines(text, sel, |line| {
        let parsed = prefix::parse(line);
        let marker = marker_text(&parsed, format, all);
        let quote = quote_text(&line[parsed.indent..parsed.quote_end()], format, all);
        let head = format!("{}{quote}{marker}", &line[..parsed.indent]);
        Rewrite {
            new_prefix: head.len(),
            text: format!("{head}{}", &line[parsed.len..]),
            old_prefix: parsed.len,
        }
    })
}

fn has_format(parsed: &Prefix, format: LineFormat) -> bool {
    match format {
        LineFormat::Bullet => matches!(parsed.marker, Some(Marker::Bullet(_))),
        LineFormat::Checkbox => matches!(parsed.marker, Some(Marker::Check { .. })),
        LineFormat::Quote => parsed.quote > 0,
    }
}

fn marker_text(parsed: &Prefix, format: LineFormat, remove: bool) -> String {
    let keep = match &parsed.marker {
        Some(Marker::Bullet(c)) => format!("{c} "),
        Some(Marker::Check { bullet, done }) => {
            format!("{bullet} [{}] ", if *done { 'x' } else { ' ' })
        }
        Some(Marker::Number { value, delimiter }) => format!("{value}{delimiter} "),
        None => String::new(),
    };
    match (format, remove) {
        (LineFormat::Quote, _) => keep,
        (LineFormat::Bullet, true) | (LineFormat::Checkbox, true) => String::new(),
        (LineFormat::Bullet, false) => "- ".to_string(),
        (LineFormat::Checkbox, false) if matches!(parsed.marker, Some(Marker::Check { .. })) => {
            keep
        }
        (LineFormat::Checkbox, false) => "- [ ] ".to_string(),
    }
}

fn quote_text(existing: &str, format: LineFormat, remove: bool) -> String {
    match (format, remove) {
        (LineFormat::Quote, true) => String::new(),
        (LineFormat::Quote, false) if existing.is_empty() => "> ".to_string(),
        _ => existing.to_string(),
    }
}

/// Cycles the heading level of the selected lines: none, h1, h2, h3, h4, none.
pub fn cycle_heading(text: &str, sel: Range<usize>) -> Edit {
    let first = &text[line_start(text, sel.start)..line_end(text, sel.start)];
    let next = match heading_level(first) {
        0..=3 => heading_level(first) + 1,
        _ => 0,
    };
    rewrite_lines(text, sel, |line| {
        let old_prefix = heading_prefix_len(line);
        let head = if next == 0 {
            String::new()
        } else {
            format!("{} ", "#".repeat(next))
        };
        Rewrite {
            new_prefix: head.len(),
            text: format!("{head}{}", &line[old_prefix..]),
            old_prefix,
        }
    })
}

pub fn heading_level(line: &str) -> usize {
    let hashes = line.len() - line.trim_start_matches('#').len();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        hashes
    } else {
        0
    }
}

fn heading_prefix_len(line: &str) -> usize {
    match heading_level(line) {
        0 => 0,
        hashes => hashes + 1,
    }
}

/// Enter with a caret and no selection: continues lists, numbered lists, quotes and
/// checkboxes, and leaves them on an empty item. `None` means a plain newline.
pub fn enter(text: &str, caret: usize) -> Option<Edit> {
    let start = line_start(text, caret);
    let end = line_end(text, caret);
    let line = &text[start..end];
    let parsed = prefix::parse(line);
    if parsed.marker.is_none() && parsed.quote == 0 {
        return (parsed.indent > 0 && caret - start >= parsed.indent).then(|| {
            let insert = format!("\n{}", &line[..parsed.indent]);
            Edit::caret_at(caret..caret, insert, caret + 1 + parsed.indent)
        });
    }
    if caret - start < parsed.len {
        return None;
    }
    if line[parsed.len..].trim().is_empty() && caret == end {
        return Some(Edit::caret_at(start..end, String::new(), start));
    }
    let insert = format!("\n{}", prefix::continuation(line, &parsed));
    let caret_after = caret + insert.len();
    Some(Edit::caret_at(caret..caret, insert, caret_after))
}

/// Ctrl+Enter: toggles the checkbox of the caret line, adding one to a plain or list line.
pub fn toggle_checkbox(text: &str, caret: usize) -> Edit {
    rewrite_lines(text, caret..caret, |line| {
        let parsed = prefix::parse(line);
        let marker = match &parsed.marker {
            Some(Marker::Check { bullet, done }) => {
                format!("{bullet} [{}] ", if *done { ' ' } else { 'x' })
            }
            Some(Marker::Bullet(c)) => format!("{c} [ ] "),
            Some(Marker::Number { value, delimiter }) => format!("{value}{delimiter} [ ] "),
            None => "- [ ] ".to_string(),
        };
        let head = format!("{}{marker}", &line[..parsed.quote_end()]);
        Rewrite {
            new_prefix: head.len(),
            text: format!("{head}{}", &line[parsed.len..]),
            old_prefix: parsed.len,
        }
    })
}
