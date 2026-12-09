//! Markdown table model: parse rows, align columns by display width.
//! A literal `|` inside a cell is written `\|`.

use std::ops::Range;

use unicode_width::UnicodeWidthStr;

const MIN_WIDTH: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    None,
    Left,
    Right,
    Center,
}

/// A cell of a raw line: the span between two separators and its trimmed content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellSpan {
    pub outer: Range<usize>,
    pub content: Range<usize>,
}

pub fn is_row(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

/// Byte positions of the unescaped `|` separators of a line.
fn separators(line: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut escaped = false;
    for (at, c) in line.char_indices() {
        match (escaped, c) {
            (true, _) => escaped = false,
            (false, '\\') => escaped = true,
            (false, '|') => found.push(at),
            _ => {}
        }
    }
    found
}

/// The cells of a row line, with their positions inside the line.
pub fn cell_spans(line: &str) -> Vec<CellSpan> {
    let bars = separators(line);
    let Some(&first) = bars.first() else {
        return Vec::new();
    };
    let content_end = line.trim_end().len();
    let mut ends = bars[1..].to_vec();
    let closed = bars.len() >= 2 && bars.last() == Some(&(content_end - 1));
    if !closed {
        ends.push(content_end);
    }
    let mut from = first + 1;
    ends.into_iter()
        .map(|end| {
            let cell = span(line, from..end);
            from = end + 1;
            cell
        })
        .collect()
}

fn span(line: &str, outer: Range<usize>) -> CellSpan {
    let raw = &line[outer.clone()];
    let lead = raw.len() - raw.trim_start().len();
    let content = raw.trim();
    let start = outer.start
        + if content.is_empty() {
            raw.len().min(1)
        } else {
            lead
        };
    CellSpan {
        content: start..start + content.len(),
        outer,
    }
}

pub struct Table {
    pub rows: Vec<Vec<String>>,
    pub aligns: Vec<Align>,
    /// Index of the `---` row, when the table has one.
    pub divider: Option<usize>,
}

impl Table {
    pub fn parse(block: &str) -> Self {
        let mut rows: Vec<Vec<String>> = block
            .split('\n')
            .map(|line| {
                let cells = cell_spans(line);
                cells
                    .iter()
                    .map(|c| line[c.content.clone()].to_string())
                    .collect()
            })
            .collect();
        let divider = rows.get(1).filter(|row| is_divider(row)).map(|_| 1);
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let aligns = (0..columns)
            .map(|c| {
                let cell = divider.and_then(|d| rows[d].get(c));
                cell.map_or(Align::None, |cell| align_of(cell))
            })
            .collect();
        for row in &mut rows {
            row.resize(columns, String::new());
        }
        Self {
            rows,
            aligns,
            divider,
        }
    }

    pub fn columns(&self) -> usize {
        self.aligns.len()
    }

    pub fn empty_row(&self) -> Vec<String> {
        vec![String::new(); self.columns()]
    }

    /// Every row padded to its column width, one string per row.
    pub fn render(&self) -> Vec<String> {
        let widths: Vec<usize> = (0..self.columns())
            .map(|c| {
                let widest = self
                    .rows
                    .iter()
                    .enumerate()
                    .filter(|(r, _)| Some(*r) != self.divider);
                let widest = widest.map(|(_, row)| UnicodeWidthStr::width(row[c].as_str()));
                widest.max().unwrap_or(0).max(MIN_WIDTH)
            })
            .collect();
        (0..self.rows.len())
            .map(|r| self.render_row(r, &widths))
            .collect()
    }

    fn render_row(&self, row: usize, widths: &[usize]) -> String {
        let cells: Vec<String> = (0..self.columns())
            .map(|c| match self.divider == Some(row) {
                true => divider_cell(self.aligns[c], widths[c]),
                false => pad(&self.rows[row][c], self.aligns[c], widths[c]),
            })
            .collect();
        format!("| {} |", cells.join(" | "))
    }
}

fn is_divider(row: &[String]) -> bool {
    !row.is_empty()
        && row.iter().all(|cell| {
            let core = cell.trim_matches(':');
            !core.is_empty() && core.chars().all(|c| c == '-')
        })
}

fn align_of(cell: &str) -> Align {
    match (cell.starts_with(':'), cell.ends_with(':')) {
        (true, true) => Align::Center,
        (true, false) => Align::Left,
        (false, true) => Align::Right,
        (false, false) => Align::None,
    }
}

fn divider_cell(align: Align, width: usize) -> String {
    match align {
        Align::None => "-".repeat(width),
        Align::Left => format!(":{}", "-".repeat(width - 1)),
        Align::Right => format!("{}:", "-".repeat(width - 1)),
        Align::Center => format!(":{}:", "-".repeat(width - 2)),
    }
}

fn pad(cell: &str, align: Align, width: usize) -> String {
    let gap = width.saturating_sub(UnicodeWidthStr::width(cell));
    match align {
        Align::None | Align::Left => format!("{cell}{}", " ".repeat(gap)),
        Align::Right => format!("{}{cell}", " ".repeat(gap)),
        Align::Center => format!("{}{cell}{}", " ".repeat(gap / 2), " ".repeat(gap - gap / 2)),
    }
}

/// Aligns the columns of a table given as text (one row per line).
pub fn align(block: &str) -> String {
    Table::parse(block).render().join("\n")
}
