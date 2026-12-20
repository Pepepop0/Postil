//! The Settings search: case and accent insensitive, so "configuracoes" finds "Configurações".

fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(unaccent)
        .collect()
}

fn unaccent(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        other => other,
    }
}

/// An empty query matches everything; otherwise one of the texts must contain it.
pub fn matches(query: &str, texts: &[&str]) -> bool {
    let query = fold(query.trim());
    query.is_empty() || texts.iter().any(|text| fold(text).contains(&query))
}
