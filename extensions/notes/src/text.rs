//! Text helpers: search folding and the one-line preview of a note body.

const MAX_PREVIEW_CHARS: usize = 160;

fn strip_accent(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'é' | 'è' | 'ê' | 'ë' | 'ē' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
        'ñ' | 'ń' => 'n',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'ū' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

/// Lowercases and removes accents, so searches ignore both.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(strip_accent)
        .collect()
}

pub fn is_blank(body: &str) -> bool {
    body.trim().is_empty()
}

/// First non-empty line of the body with the markdown syntax removed.
pub fn preview(body: &str) -> String {
    body.lines()
        .map(plain_line)
        .find(|line| !line.is_empty())
        .map(|line| line.chars().take(MAX_PREVIEW_CHARS).collect())
        .unwrap_or_default()
}

fn plain_line(line: &str) -> String {
    let line = line.trim();
    let line = line.trim_start_matches('#').trim_start();
    let line = line.trim_start_matches('>').trim_start();
    strip_inline(strip_list_marker(line)).trim().to_owned()
}

fn strip_list_marker(line: &str) -> &str {
    let bullet = ["- ", "* ", "+ "]
        .iter()
        .find_map(|marker| line.strip_prefix(marker));
    if let Some(rest) = bullet {
        return ["[ ] ", "[x] ", "[X] "]
            .iter()
            .find_map(|check| rest.strip_prefix(check))
            .unwrap_or(rest);
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    match line[digits..].strip_prefix(". ") {
        Some(rest) if digits > 0 => rest,
        _ => line,
    }
}

fn strip_inline(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        if let Some((label, tail)) = link(rest) {
            out.push_str(label);
            rest = tail;
            continue;
        }
        if !matches!(c, '*' | '`' | '~') {
            out.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// `[label](url)` or `![label](url)` at the start of `text`: the label and what follows.
fn link(text: &str) -> Option<(&str, &str)> {
    let inner = text.strip_prefix('!').unwrap_or(text).strip_prefix('[')?;
    let close = inner.find("](")?;
    let after = &inner[close + 2..];
    let end = after.find(')')?;
    Some((&inner[..close], &after[end + 1..]))
}
