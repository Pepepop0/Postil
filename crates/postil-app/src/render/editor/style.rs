//! Live Markdown styling of the editor text: block kinds and inline spans per line,
//! and the projection of a line to what is displayed (syntax markers hidden or shown).

use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;

use super::format::heading_level;
use super::inline::{scan, whole_image};
use super::prefix::{self, Marker};
use super::table;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub link: bool,
    /// Syntax characters (`**`, `#`, backticks, `>`): dimmed, hidden off the caret line.
    pub marker: bool,
    pub list_marker: bool,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleSpan {
    pub range: Range<usize>,
    pub look: Look,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LineKind {
    Plain,
    Heading(u8),
    Quote,
    Fence,
    Code,
    Table,
    Rule,
    /// A line holding only `![alt](path)`.
    Image {
        alt: String,
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineStyle {
    pub kind: LineKind,
    /// Ordered and disjoint, as the highlights of a text need them.
    pub spans: Vec<StyleSpan>,
}

/// The style of every line of `text`, fenced code carried across lines.
pub fn style_document(text: &str) -> Vec<LineStyle> {
    let mut in_fence = false;
    text.split('\n')
        .map(|line| {
            if line.trim_start().starts_with("```") {
                in_fence = !in_fence;
                return LineStyle::whole_marker(LineKind::Fence, line);
            }
            if in_fence {
                return LineStyle::plain(LineKind::Code);
            }
            style_line(line)
        })
        .collect()
}

impl LineStyle {
    fn plain(kind: LineKind) -> Self {
        Self {
            kind,
            spans: Vec::new(),
        }
    }

    fn whole_marker(kind: LineKind, line: &str) -> Self {
        let marker = Look {
            marker: true,
            ..Look::default()
        };
        let range = 0..line.len();
        Self {
            kind,
            spans: vec![StyleSpan {
                range,
                look: marker,
            }],
        }
    }
}

fn span(range: Range<usize>, look: Look) -> StyleSpan {
    StyleSpan { range, look }
}

pub fn style_line(line: &str) -> LineStyle {
    if line.trim().is_empty() {
        return LineStyle::plain(LineKind::Plain);
    }
    if table::is_row(line) {
        return LineStyle::plain(LineKind::Table);
    }
    if is_rule(line) {
        return LineStyle::plain(LineKind::Rule);
    }
    let level = heading_level(line);
    if level > 0 {
        let marker = Look {
            marker: true,
            ..Look::default()
        };
        let mut spans = vec![span(0..level + 1, marker)];
        scan(line, level + 1..line.len(), Look::default(), &mut spans);
        return LineStyle {
            kind: LineKind::Heading(level as u8),
            spans,
        };
    }
    block_line(line)
}

fn is_rule(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.len() >= 3
        && ["-", "*", "_"]
            .iter()
            .any(|c| trimmed.chars().all(|x| c.starts_with(x)))
}

fn block_line(line: &str) -> LineStyle {
    let parsed = prefix::parse(line);
    let mut spans = Vec::new();
    if parsed.quote > 0 {
        let marker = Look {
            marker: true,
            ..Look::default()
        };
        spans.push(span(parsed.indent..parsed.quote_end(), marker));
    }
    let mut look = Look::default();
    if let Some(marker) = &parsed.marker {
        look.done = matches!(marker, Marker::Check { done: true, .. });
        let bullet = Look {
            list_marker: true,
            ..Look::default()
        };
        spans.push(span(parsed.quote_end()..parsed.len, bullet));
    }
    scan(line, parsed.len..line.len(), look, &mut spans);
    let kind = if parsed.quote > 0 {
        LineKind::Quote
    } else {
        match whole_image(line.trim()) {
            Some((alt, path)) => LineKind::Image {
                alt: alt.to_string(),
                path: path.to_string(),
            },
            None => LineKind::Plain,
        }
    };
    LineStyle { kind, spans }
}

/// What a line shows: the displayed text, the source ranges left out of it, and the style
/// runs over the displayed text.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Projection {
    pub text: String,
    /// Sorted, disjoint and non-adjacent source ranges that are not displayed.
    pub hidden: Vec<Range<usize>>,
    pub runs: Vec<(Range<usize>, Look)>,
}

impl LineStyle {
    /// `reveal`: the caret is on this line, so markers stay visible (dimmed by their look).
    pub fn project(&self, line: &str, reveal: bool) -> Projection {
        if reveal {
            return Projection {
                text: line.to_string(),
                hidden: Vec::new(),
                runs: self
                    .spans
                    .iter()
                    .map(|s| (s.range.clone(), s.look))
                    .collect(),
            };
        }
        let hidden = merge(
            self.spans
                .iter()
                .filter(|s| s.look.marker)
                .map(|s| s.range.clone()),
        );
        Projection::hiding(line, hidden, &self.spans)
    }
}

impl Projection {
    /// The whole line left out: an image line drawn as a picture.
    pub fn hide_all(line: &str) -> Self {
        Self::hiding(line, std::iter::once(0..line.len()).collect(), &[])
    }

    fn hiding(line: &str, hidden: Vec<Range<usize>>, spans: &[StyleSpan]) -> Self {
        let mut text = String::new();
        let mut from = 0;
        for gap in &hidden {
            text.push_str(&line[from..gap.start]);
            from = gap.end;
        }
        text.push_str(&line[from..]);
        let mut projection = Self {
            text,
            hidden,
            runs: Vec::new(),
        };
        projection.runs = spans
            .iter()
            .filter(|s| !s.look.marker)
            .map(|s| {
                (
                    projection.to_display(s.range.start)..projection.to_display(s.range.end),
                    s.look,
                )
            })
            .collect();
        projection
    }

    /// Source offset of a displayed offset; a position at a hidden range lands after it.
    pub fn to_source(&self, display: usize) -> usize {
        self.hidden.iter().fold(
            display,
            |at, gap| if gap.start <= at { at + gap.len() } else { at },
        )
    }

    /// Displayed offset of a source offset; a position inside a hidden range lands on its start.
    pub fn to_display(&self, source: usize) -> usize {
        self.hidden.iter().fold(source, |at, gap| {
            if source >= gap.end {
                at - gap.len()
            } else if source > gap.start {
                at - (source - gap.start)
            } else {
                at
            }
        })
    }
}

fn merge(ranges: impl Iterator<Item = Range<usize>>) -> Vec<Range<usize>> {
    let mut merged: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match merged.last_mut() {
            Some(last) if last.end >= range.start => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

/// Styles of a whole text plus the marker-hiding projection of each line, built on demand:
/// frames that change nothing in the text reuse them instead of rebuilding every line.
pub struct StyleCache {
    pub lines: Vec<LineStyle>,
    hidden: RefCell<Vec<Option<Rc<Projection>>>>,
    projections_built: Cell<usize>,
}

impl StyleCache {
    pub fn new(text: &str) -> Self {
        let lines = style_document(text);
        let hidden = RefCell::new(vec![None; lines.len()]);
        Self {
            lines,
            hidden,
            projections_built: Cell::new(0),
        }
    }

    /// The projection of line `index` with its markers hidden (the line is off the caret).
    pub fn hidden(&self, index: usize, line: &str) -> Option<Rc<Projection>> {
        let style = self.lines.get(index)?;
        let mut slots = self.hidden.borrow_mut();
        let slot = slots.get_mut(index)?;
        let projection = slot.get_or_insert_with(|| {
            self.projections_built.set(self.projections_built.get() + 1);
            Rc::new(style.project(line, false))
        });
        Some(projection.clone())
    }

    /// How many projections were computed (as opposed to served from the cache).
    pub fn projections_built(&self) -> usize {
        self.projections_built.get()
    }
}
