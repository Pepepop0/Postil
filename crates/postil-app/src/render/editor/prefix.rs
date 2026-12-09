//! The structural prefix of a Markdown line: indentation, quote marks and a list marker.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marker {
    Bullet(char),
    Number { value: u64, delimiter: char },
    Check { bullet: char, done: bool },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prefix {
    /// Bytes of leading whitespace.
    pub indent: usize,
    /// Bytes after the indent taken by `>` marks and their spaces.
    pub quote: usize,
    pub marker: Option<Marker>,
    /// Bytes of the whole prefix, including the space after the marker.
    pub len: usize,
}

impl Prefix {
    pub fn quote_end(&self) -> usize {
        self.indent + self.quote
    }
}

pub fn parse(line: &str) -> Prefix {
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    let quote = quote_len(&line[indent..]);
    let start = indent + quote;
    let (marker, marker_len) = match marker(&line[start..]) {
        Some((marker, len)) => (Some(marker), len),
        None => (None, 0),
    };
    Prefix {
        indent,
        quote,
        marker,
        len: start + marker_len,
    }
}

fn quote_len(rest: &str) -> usize {
    let mut len = 0;
    while rest[len..].starts_with('>') {
        len += 1;
        if rest[len..].starts_with(' ') {
            len += 1;
        }
    }
    len
}

/// The marker and its length including the trailing space.
fn marker(rest: &str) -> Option<(Marker, usize)> {
    let first = rest.chars().next()?;
    if matches!(first, '-' | '*' | '+') && rest[1..].starts_with(' ') {
        return Some(bullet(first, rest));
    }
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if !(1..=9).contains(&digits) {
        return None;
    }
    let delimiter = rest[digits..]
        .chars()
        .next()
        .filter(|c| matches!(c, '.' | ')'))?;
    if !rest[digits + 1..].starts_with(' ') {
        return None;
    }
    let value = rest[..digits].parse().ok()?;
    Some((Marker::Number { value, delimiter }, digits + 2))
}

fn bullet(bullet: char, rest: &str) -> (Marker, usize) {
    let after = &rest[2..];
    for (box_text, done) in [("[ ]", false), ("[x]", true), ("[X]", true)] {
        let closed = after
            .strip_prefix(box_text)
            .is_some_and(|tail| tail.is_empty() || tail.starts_with(' '));
        if closed {
            let spaces = usize::from(after[box_text.len()..].starts_with(' '));
            return (Marker::Check { bullet, done }, 2 + box_text.len() + spaces);
        }
    }
    (Marker::Bullet(bullet), 2)
}

/// The prefix a new line below `line` starts with, to continue its list or quote.
pub fn continuation(line: &str, prefix: &Prefix) -> String {
    let mut next = line[..prefix.quote_end()].to_string();
    match &prefix.marker {
        Some(Marker::Bullet(c)) => next.push_str(&format!("{c} ")),
        Some(Marker::Check { bullet, .. }) => next.push_str(&format!("{bullet} [ ] ")),
        Some(Marker::Number { value, delimiter }) => {
            next.push_str(&format!("{}{delimiter} ", value + 1))
        }
        None => {}
    }
    next
}
