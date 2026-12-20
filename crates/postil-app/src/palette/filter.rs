//! Filtering and ranking of palette entries: substring match, ignoring case and accents.

use std::ops::Range;

/// An entry that matched: its index in the input and where the query sits in its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Match {
    pub index: usize,
    /// Byte range of the label covered by the query; empty for an empty query.
    pub range: Range<usize>,
}

/// The labels that contain `query`, prefix matches first, each group in input order.
/// An empty query keeps every label.
pub fn rank(query: &str, labels: &[&str]) -> Vec<Match> {
    let needle = fold(query.trim());
    let found = labels.iter().enumerate().filter_map(|(index, label)| {
        let range = find(&needle, label)?;
        Some(Match { index, range })
    });
    let (prefix, inner): (Vec<Match>, Vec<Match>) = found.partition(|m| m.range.start == 0);
    prefix.into_iter().chain(inner).collect()
}

/// Lowercase with the Latin accents removed; one char in, one char out, so offsets line up.
pub fn fold(text: &str) -> Vec<char> {
    text.chars().map(fold_char).collect()
}

fn fold_char(c: char) -> char {
    let lower = c.to_lowercase().next().unwrap_or(c);
    match lower {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'è' | 'é' | 'ê' | 'ë' | 'ē' => 'e',
        'ì' | 'í' | 'î' | 'ï' | 'ī' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' => 'o',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' => 'u',
        'ý' | 'ÿ' => 'y',
        other => other,
    }
}

/// The byte range of the first occurrence of `needle` in `label`.
fn find(needle: &[char], label: &str) -> Option<Range<usize>> {
    if needle.is_empty() {
        return Some(0..0);
    }
    let folded = fold(label);
    let start = folded.windows(needle.len()).position(|w| w == needle)?;
    let mut offsets = label.char_indices().map(|(at, _)| at);
    let begin = offsets.nth(start)?;
    let end = offsets.nth(needle.len() - 1).unwrap_or(label.len());
    Some(begin..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_query_keeps_everything_in_order() {
        let found = rank("  ", &["b", "a"]);
        assert_eq!(found.iter().map(|m| m.index).collect::<Vec<_>>(), [0, 1]);
    }

    #[test]
    fn prefix_matches_come_first_then_inner_ones_in_input_order() {
        let labels = ["Abrir Configurações", "Ir para Notas", "Ativar Tarefas"];
        let found = rank("a", &labels);
        assert_eq!(found.iter().map(|m| m.index).collect::<Vec<_>>(), [0, 2, 1]);
    }

    #[test]
    fn ignores_case_and_accents_and_reports_the_byte_range() {
        let labels = ["Abrir Configurações"];
        let found = rank("CONFIGURACOES", &labels);
        assert_eq!(found.len(), 1);
        assert_eq!(&labels[0][found[0].range.clone()], "Configurações");
        assert!(rank("configuraçõ", &labels).len() == 1);
        assert!(rank("xyz", &labels).is_empty());
    }
}
