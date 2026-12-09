//! Validated issue keys: the only way a key reaches a request path or a JQL clause.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueKey(String);

impl IssueKey {
    /// Accepts `^[A-Za-z][A-Za-z0-9_]+-\d+$` and normalizes to uppercase.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (project, number) = text.rsplit_once('-')?;
        let mut chars = project.chars();
        let first_is_letter = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
        let rest = chars.as_str();
        let valid = first_is_letter
            && !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit());
        valid.then(|| Self(text.to_ascii_uppercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for IssueKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
