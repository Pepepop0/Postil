//! Inline Markdown scanner for one line: emphasis, code, links and images, with the
//! positions of their syntax markers so the editor can dim or hide them.

use std::ops::Range;

use super::style::{Look, StyleSpan};

struct Found {
    open: Range<usize>,
    inner: Range<usize>,
    close: Range<usize>,
    /// The look of the inner text, relative to the surrounding one.
    effect: Effect,
}

type Effect = fn(&mut Look);

const EMPHASIS: [(&str, Effect); 5] = [
    ("**", |l| l.bold = true),
    ("__", |l| l.bold = true),
    ("~~", |l| l.strike = true),
    ("*", |l| l.italic = true),
    ("_", |l| l.italic = true),
];

/// Appends the spans of `line[range]` in order and without overlap; plain text with the
/// default look produces no span.
pub fn scan(line: &str, range: Range<usize>, look: Look, out: &mut Vec<StyleSpan>) {
    let mut at = range.start;
    let mut plain = at;
    while at < range.end {
        let Some(c) = line[at..range.end].chars().next() else {
            break;
        };
        if c == '\\' {
            at += 1 + line[at + 1..range.end]
                .chars()
                .next()
                .map_or(0, char::len_utf8);
            continue;
        }
        let Some(found) = construct(line, at, range.end) else {
            at += c.len_utf8();
            continue;
        };
        push(out, plain..at, look);
        emit(line, &found, look, out);
        at = found.close.end;
        plain = at;
    }
    push(out, plain..range.end, look);
}

fn push(out: &mut Vec<StyleSpan>, range: Range<usize>, look: Look) {
    if !range.is_empty() && look != Look::default() {
        out.push(StyleSpan { range, look });
    }
}

fn emit(line: &str, found: &Found, look: Look, out: &mut Vec<StyleSpan>) {
    let marker = Look {
        marker: true,
        ..Look::default()
    };
    out.push(StyleSpan {
        range: found.open.clone(),
        look: marker,
    });
    let mut inner = look;
    (found.effect)(&mut inner);
    if inner.code && !look.code {
        push(out, found.inner.clone(), inner);
    } else {
        scan(line, found.inner.clone(), inner, out);
    }
    out.push(StyleSpan {
        range: found.close.clone(),
        look: marker,
    });
}

fn construct(line: &str, at: usize, end: usize) -> Option<Found> {
    let rest = &line[at..end];
    match rest.chars().next()? {
        '`' => code(line, at, end),
        '!' if rest.starts_with("![") => bracketed(line, at + 1, end, at),
        '[' => bracketed(line, at, end, at),
        '*' | '_' | '~' => emphasis(line, at, end),
        _ => None,
    }
}

fn code(line: &str, at: usize, end: usize) -> Option<Found> {
    let ticks = line[at..end].chars().take_while(|c| *c == '`').count();
    let fence = "`".repeat(ticks);
    let from = at + ticks;
    let mut search = from;
    while let Some(found) = line[search..end].find(&fence) {
        let close = search + found;
        let longer = line[close + ticks..end].starts_with('`');
        if !longer && close > from {
            return Some(Found {
                open: at..from,
                inner: from..close,
                close: close..close + ticks,
                effect: |l| l.code = true,
            });
        }
        search = close + ticks;
        if longer {
            search += line[search..end].chars().take_while(|c| *c == '`').count();
        }
    }
    None
}

/// `[text](target)` starting at the `[` at `bracket`; the marker opens at `open`.
fn bracketed(line: &str, bracket: usize, end: usize, open: usize) -> Option<Found> {
    let text_start = bracket + 1;
    let mid = text_start + line[text_start..end].find("](")?;
    let close_paren = mid + 2 + line[mid + 2..end].find(')')?;
    (mid > text_start).then(|| Found {
        open: open..text_start,
        inner: text_start..mid,
        close: mid..close_paren + 1,
        effect: |l| l.link = true,
    })
}

fn emphasis(line: &str, at: usize, end: usize) -> Option<Found> {
    EMPHASIS
        .iter()
        .filter(|(delim, _)| line[at..end].starts_with(delim))
        .find_map(|(delim, effect)| pair(line, (at, end), delim, *effect))
}

fn word(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric())
}

fn pair(
    line: &str,
    (at, end): (usize, usize),
    delim: &str,
    effect: fn(&mut Look),
) -> Option<Found> {
    let width = delim.len();
    let mark = delim.chars().next()?;
    let start = at + width;
    let first = line[start..end].chars().next()?;
    let underscore = mark == '_';
    let opens = !first.is_whitespace() && !(width == 1 && first == mark);
    if !opens || (underscore && word(line[..at].chars().next_back())) {
        return None;
    }
    let mut at_j = start;
    while at_j < end {
        let c = line[at_j..end].chars().next()?;
        if c == '\\' {
            at_j += 1 + line[at_j + 1..end].chars().next().map_or(0, char::len_utf8);
            continue;
        }
        if at_j > start && line[at_j..end].starts_with(delim) {
            let before = line[..at_j].chars().next_back();
            let after = line[at_j + width..end].chars().next();
            let single_run = width == 1 && after == Some(mark);
            let closes = !before.is_some_and(char::is_whitespace)
                && !single_run
                && !(underscore && word(after));
            if closes {
                return Some(Found {
                    open: at..start,
                    inner: start..at_j,
                    close: at_j..at_j + width,
                    effect,
                });
            }
        }
        at_j += c.len_utf8();
    }
    None
}

/// `![alt](path)` filling the whole of `text`: the alt text and the path.
pub fn whole_image(text: &str) -> Option<(&str, &str)> {
    let found = text
        .starts_with("![")
        .then(|| bracketed(text, 1, text.len(), 0))
        .flatten()?;
    (found.close.end == text.len()).then(|| {
        let path = &text[found.close.start + 2..found.close.end - 1];
        (&text[found.inner], path)
    })
}
