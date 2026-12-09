//! Table editing commands: Tab and Shift+Tab between cells, Enter for rows, the template.

use std::ops::Range;

use super::edit::Edit;
use super::motion::{line_end, line_start};
use super::table::{Table, align, cell_spans, is_row};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Next,
    Previous,
}

const TEMPLATE: &str = "| Coluna 1 | Coluna 2 |\n| --- | --- |\n|  |  |";

struct Located {
    block: Range<usize>,
    row: usize,
    cell: usize,
}

/// Whether the caret is on a table row.
pub fn in_table(text: &str, caret: usize) -> bool {
    is_row(&text[line_start(text, caret)..line_end(text, caret)])
}

fn locate(text: &str, caret: usize) -> Option<Located> {
    let line = |at: usize| &text[line_start(text, at)..line_end(text, at)];
    if !is_row(line(caret)) {
        return None;
    }
    let mut start = line_start(text, caret);
    while start > 0 && is_row(line(start - 1)) {
        start = line_start(text, start - 1);
    }
    let mut end = line_end(text, caret);
    while end < text.len() && is_row(line(end + 1)) {
        end = line_end(text, end + 1);
    }
    let row = text[start..line_start(text, caret)].matches('\n').count();
    let spans = cell_spans(line(caret));
    let within = caret - line_start(text, caret);
    let cell = spans.iter().position(|s| within <= s.outer.end);
    Some(Located {
        block: start..end,
        row,
        cell: cell.unwrap_or(spans.len().saturating_sub(1)),
    })
}

/// Replaces the table by its aligned form with the content of `target` selected.
fn rewrite(block: &Range<usize>, table: &Table, target: (usize, usize)) -> Edit {
    let lines = table.render();
    let before: usize = lines[..target.0].iter().map(|l| l.len() + 1).sum();
    let line_at = block.start + before;
    let spans = cell_spans(&lines[target.0]);
    let content = spans
        .get(target.1)
        .map_or(0..0, |s| line_at + s.content.start..line_at + s.content.end);
    Edit {
        range: block.clone(),
        insert: lines.join("\n"),
        select: content,
    }
}

/// Moves to the next or previous cell and aligns the table. Tab in the last cell adds a row.
pub fn tab(text: &str, caret: usize, step: Step) -> Option<Edit> {
    let at = locate(text, caret)?;
    let mut table = Table::parse(&text[at.block.clone()]);
    let divider = table.divider;
    let skip = move |row: usize, step: Step| match (divider == Some(row), step) {
        (false, _) => row,
        (true, Step::Next) => row + 1,
        (true, Step::Previous) => row - 1,
    };
    let last = table.columns().saturating_sub(1);
    let target = match step {
        Step::Next if at.cell < last => (at.row, at.cell + 1),
        Step::Next => (skip(at.row + 1, step), 0),
        Step::Previous if at.cell > 0 => (at.row, at.cell - 1),
        Step::Previous if at.row > 0 => (skip(at.row - 1, step), last),
        Step::Previous => (at.row, at.cell),
    };
    if target.0 >= table.rows.len() {
        table.rows.push(table.empty_row());
    }
    Some(rewrite(&at.block, &table, target))
}

/// Enter on a row adds a row below; on an empty row it removes the row and leaves the table.
pub fn enter(text: &str, caret: usize) -> Option<Edit> {
    let at = locate(text, caret)?;
    let mut table = Table::parse(&text[at.block.clone()]);
    let empty = table.rows[at.row].iter().all(String::is_empty);
    if empty && table.divider != Some(at.row) {
        let (start, end) = (line_start(text, caret), line_end(text, caret));
        return Some(Edit::caret_at(start..end, String::new(), start));
    }
    let below = if at.row == 0 && table.divider.is_some() {
        2
    } else {
        at.row + 1
    };
    table.rows.insert(below, table.empty_row());
    Some(rewrite(&at.block, &table, (below, 0)))
}

/// A 2x2 table at the caret line, or below it when the line has text.
pub fn insert_template(text: &str, caret: usize) -> Edit {
    let (start, end) = (line_start(text, caret), line_end(text, caret));
    let block = align(TEMPLATE);
    let blank = text[start..end].trim().is_empty();
    let (range, lead) = if blank {
        (start..end, "")
    } else {
        (end..end, "\n\n")
    };
    let tail = if end < text.len() { "\n" } else { "" };
    let origin = range.start + lead.len();
    let first = cell_spans(block.lines().next().unwrap_or_default());
    let select = first.first().map_or(origin..origin, |c| {
        origin + c.content.start..origin + c.content.end
    });
    Edit {
        range,
        insert: format!("{lead}{block}{tail}"),
        select,
    }
}
