//! File names derived from note titles.

pub const UNTITLED: &str = "Sem título";
pub const EXTENSION: &str = ".md";
const MAX_CHARS: usize = 100;

fn is_forbidden(c: char) -> bool {
    matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control()
}

fn is_edge(c: char) -> bool {
    c.is_whitespace() || c == '.'
}

/// Turns a title into a safe file stem: forbidden characters become `-`, edges are trimmed,
/// at most 100 characters, never empty and never starting with a dot.
pub fn sanitize_title(title: &str) -> String {
    let replaced: String = title
        .chars()
        .map(|c| if is_forbidden(c) { '-' } else { c })
        .collect();
    let cut: String = replaced
        .trim_matches(is_edge)
        .chars()
        .take(MAX_CHARS)
        .collect();
    let stem = cut.trim_matches(is_edge);
    if stem.is_empty() {
        return UNTITLED.to_owned();
    }
    stem.to_owned()
}

/// `base`, or `base (2)`, `base (3)`... for the first one `taken` does not claim.
pub fn unique_name(base: &str, taken: &dyn Fn(&str) -> bool) -> String {
    if !taken(base) {
        return base.to_owned();
    }
    let mut n: u32 = 2;
    loop {
        let candidate = format!("{base} ({n})");
        if !taken(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

pub fn file_name(stem: &str) -> String {
    format!("{stem}{EXTENSION}")
}

pub fn stem(file: &str) -> &str {
    file.strip_suffix(EXTENSION).unwrap_or(file)
}

/// Root-level `*.md` without a leading dot.
pub fn is_note_name(name: &str) -> bool {
    name.ends_with(EXTENSION) && !name.starts_with('.')
}

pub fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        return name.to_owned();
    }
    format!("{dir}/{name}")
}
