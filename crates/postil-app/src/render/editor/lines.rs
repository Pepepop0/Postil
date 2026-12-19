//! Line-level edits as pure functions: heading levels and list or quote indentation.

use std::ops::Range;

use super::edit::Edit;
use super::format::{Rewrite, rewrite_lines, touched_lines};
use super::motion::{line_end, line_start};
use super::prefix;
use super::table_nav::Step;

const INDENT: &str = "  ";

/// Cycles the heading level of the selected lines: none, h1, h2, h3, h4, none.
pub fn cycle_heading(text: &str, sel: Range<usize>) -> Edit {
    let level = heading_level(first_line(text, &sel));
    let next = if level <= 3 { level + 1 } else { 0 };
    heading_edit(text, sel, next)
}

/// Gives the selected lines heading `level`; lines whose first one already has it lose it.
pub fn set_heading(text: &str, sel: Range<usize>, level: usize) -> Edit {
    let same = heading_level(first_line(text, &sel)) == level;
    heading_edit(text, sel, if same { 0 } else { level })
}

fn first_line<'a>(text: &'a str, sel: &Range<usize>) -> &'a str {
    &text[line_start(text, sel.start)..line_end(text, sel.start)]
}

fn heading_edit(text: &str, sel: Range<usize>, level: usize) -> Edit {
    let head = if level == 0 {
        String::new()
    } else {
        format!("{} ", "#".repeat(level))
    };
    rewrite_lines(text, sel, |line| {
        let old_prefix = heading_prefix_len(line);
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

/// Tab indents, Shift+Tab outdents, by two spaces, every selected line. `None` when no selected
/// line is a list item or quote, or when there is nothing left to outdent.
pub fn shift_indent(text: &str, sel: Range<usize>, step: Step) -> Option<Edit> {
    let lines = touched_lines(text, &sel);
    let structural = text[lines].split('\n').any(|line| {
        let parsed = prefix::parse(line);
        parsed.marker.is_some() || parsed.quote > 0
    });
    if !structural {
        return None;
    }
    match step {
        Step::Next => Some(rewrite_lines(text, sel, indent)),
        Step::Previous => outdent(text, sel),
    }
}

fn indent(line: &str) -> Rewrite {
    Rewrite {
        text: format!("{INDENT}{line}"),
        old_prefix: 0,
        new_prefix: INDENT.len(),
    }
}

fn outdent(text: &str, sel: Range<usize>) -> Option<Edit> {
    let lines = touched_lines(text, &sel);
    if !text[lines].split('\n').any(|line| removable(line) > 0) {
        return None;
    }
    Some(rewrite_lines(text, sel, |line| {
        let removed = removable(line);
        Rewrite {
            text: line[removed..].to_string(),
            old_prefix: removed,
            new_prefix: 0,
        }
    }))
}

/// Leading bytes Shift+Tab takes off: two spaces, or what is there of an indent.
fn removable(line: &str) -> usize {
    if line.starts_with(INDENT) {
        return INDENT.len();
    }
    usize::from(line.starts_with([' ', '\t']))
}
