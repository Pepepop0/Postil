//! JQL for the filter chips. User text is validated or escaped here and nowhere else.

use crate::key::IssueKey;
use crate::settings::UserFilter;

const OPEN_CLAUSE: &str = "assignee = currentUser() AND statusCategory != Done";
const UPDATED_DESC: &str = "ORDER BY updated DESC";

/// A chip. `Custom` indexes the user filters from the config, sorted by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    Open,
    Sprint,
    Doing,
    Recent,
    Created,
    Watching,
    Done,
    Logged,
    Viewed,
    Custom(usize),
}

/// Where a filter's JQL may come from besides the built-in constants: the user's config.
pub struct Sources<'a> {
    pub open_jql: Option<&'a str>,
    pub custom: &'a [UserFilter],
}

struct Parts {
    clause: String,
    order: String,
}

fn parts(clause: &str, order: &str) -> Parts {
    Parts {
        clause: clause.to_owned(),
        order: order.to_owned(),
    }
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Length of `word` (ASCII case-insensitive) at the start of `bytes`, when it is a whole word.
fn word_at(bytes: &[u8], word: &str) -> Option<usize> {
    let end = word.len();
    let head = bytes.get(..end)?;
    let boundary = bytes.get(end).is_none_or(|byte| !is_word(*byte));
    (head.eq_ignore_ascii_case(word.as_bytes()) && boundary).then_some(end)
}

/// Length of `ORDER<whitespace>BY` at the start of `bytes`, whitespace being one or more of
/// any kind (spaces, tabs, newlines).
fn order_by_len(bytes: &[u8]) -> Option<usize> {
    let order = word_at(bytes, "order")?;
    let gap = bytes[order..]
        .iter()
        .take_while(|byte| byte.is_ascii_whitespace())
        .count();
    if gap == 0 {
        return None;
    }
    let by = word_at(&bytes[order + gap..], "by")?;
    Some(order + gap + by)
}

/// Byte offset of the last `ORDER BY` outside quoted strings.
fn last_order_by(jql: &str) -> Option<usize> {
    let bytes = jql.as_bytes();
    let mut quote: Option<u8> = None;
    let mut found = None;
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        match quote {
            Some(_) if byte == b'\\' => index += 1,
            Some(open) if byte == open => quote = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if (index == 0 || !is_word(bytes[index - 1]))
                && order_by_len(&bytes[index..]).is_some() =>
            {
                found = Some(index);
            }
            None => {}
        }
        index += 1;
    }
    found
}

/// Splits a user JQL at its last top-level `ORDER BY`; the order part has its whitespace
/// collapsed. Without one, everything is the clause.
fn split_order(jql: &str) -> Parts {
    match last_order_by(jql) {
        Some(at) => {
            let order: Vec<&str> = jql[at..].split_whitespace().collect();
            parts(jql[..at].trim(), &order.join(" "))
        }
        None => parts(jql.trim(), ""),
    }
}

impl Filter {
    pub const BUILT_IN: [Filter; 9] = [
        Filter::Open,
        Filter::Sprint,
        Filter::Doing,
        Filter::Recent,
        Filter::Created,
        Filter::Watching,
        Filter::Done,
        Filter::Logged,
        Filter::Viewed,
    ];

    /// The short name of a built-in filter, as written in the config; empty for a custom one.
    pub fn slug(self) -> &'static str {
        match self {
            Filter::Open => "open",
            Filter::Sprint => "sprint",
            Filter::Doing => "doing",
            Filter::Recent => "recent",
            Filter::Created => "created",
            Filter::Watching => "watching",
            Filter::Done => "done",
            Filter::Logged => "logged",
            Filter::Viewed => "viewed",
            Filter::Custom(_) => "",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Filter> {
        Filter::BUILT_IN.into_iter().find(|f| f.slug() == slug)
    }

    pub fn id(self) -> String {
        match self {
            Filter::Custom(index) => format!("filter-custom-{index}"),
            built_in => format!("filter-{}", built_in.slug()),
        }
    }

    pub fn from_id(id: &str, custom: &[UserFilter]) -> Option<Filter> {
        let built_in = Filter::BUILT_IN.into_iter().find(|f| f.id() == id);
        if built_in.is_some() {
            return built_in;
        }
        let index: usize = id.strip_prefix("filter-custom-")?.parse().ok()?;
        (index < custom.len()).then_some(Filter::Custom(index))
    }

    pub fn label(self, custom: &[UserFilter]) -> String {
        let label = match self {
            Filter::Open => "Minhas abertas",
            Filter::Sprint => "Minha sprint",
            Filter::Doing => "Em andamento",
            Filter::Recent => "Atualizadas",
            Filter::Created => "Criadas por mim",
            Filter::Watching => "Observando",
            Filter::Done => "Concluídas",
            Filter::Logged => "Apontei",
            Filter::Viewed => "Recentes",
            Filter::Custom(index) => {
                return custom
                    .get(index)
                    .map_or_else(String::new, |f| f.name.clone());
            }
        };
        label.to_owned()
    }

    pub fn is_open(self) -> bool {
        matches!(self, Filter::Open | Filter::Sprint | Filter::Doing)
    }

    fn parts(self, sources: &Sources) -> Parts {
        match self {
            Filter::Open => sources
                .open_jql
                .map(split_order)
                .unwrap_or_else(|| parts(OPEN_CLAUSE, UPDATED_DESC)),
            Filter::Sprint => parts(
                "assignee = currentUser() AND sprint in openSprints()",
                UPDATED_DESC,
            ),
            Filter::Doing => parts(
                "assignee = currentUser() AND statusCategory = \"In Progress\"",
                UPDATED_DESC,
            ),
            Filter::Recent => parts("assignee = currentUser() AND updated >= -7d", UPDATED_DESC),
            Filter::Created => parts("reporter = currentUser()", "ORDER BY created DESC"),
            Filter::Watching => parts("watcher = currentUser()", UPDATED_DESC),
            Filter::Done => parts(
                "assignee = currentUser() AND statusCategory = Done",
                UPDATED_DESC,
            ),
            Filter::Logged => parts(
                "worklogAuthor = currentUser() AND worklogDate >= startOfWeek()",
                UPDATED_DESC,
            ),
            Filter::Viewed => parts("issuekey in issueHistory()", "ORDER BY lastViewed DESC"),
            Filter::Custom(index) => sources
                .custom
                .get(index)
                .map_or_else(|| parts("", ""), |f| split_order(&f.jql)),
        }
    }
}

/// Characters Lucene (behind JQL's `text ~`) treats as operators.
const TEXT_SEARCH_RESERVED: &str = "+-&|!(){}[]^~*?:/";

/// Escapes user text for `text ~ "..."`. Two layers apply: the JQL string literal (`\\` and `"`)
/// and the text-search syntax, whose escape is itself a backslash, so each one doubles:
/// reserved characters become `\\c`, a backslash `\\\\` and a quote `\\\"`. Control characters
/// become spaces.
pub fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\\\\\"),
            '"' => out.push_str("\\\\\\\""),
            c if TEXT_SEARCH_RESERVED.contains(c) => {
                out.push_str("\\\\");
                out.push(c);
            }
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn compose(parts: Parts, text: &str) -> String {
    let clause = match (parts.clause.is_empty(), text.is_empty()) {
        (_, true) => parts.clause,
        (true, false) => format!("text ~ \"{}\"", escape_text(text)),
        (false, false) => format!("({}) AND text ~ \"{}\"", parts.clause, escape_text(text)),
    };
    format!("{clause} {}", parts.order).trim().to_owned()
}

/// The JQL for `filter` narrowed by the search `text`. An issue key searches that issue alone.
pub fn build(filter: Filter, sources: &Sources, text: &str) -> String {
    let text = text.trim();
    if let Some(key) = IssueKey::parse(text) {
        return format!("key = {key}");
    }
    compose(filter.parts(sources), text)
}

/// The same for `Minha sprint` inside a known sprint: the sprint endpoint already scopes it.
pub fn build_in_sprint(text: &str) -> String {
    let text = text.trim();
    if let Some(key) = IssueKey::parse(text) {
        return format!("key = {key}");
    }
    compose(parts("assignee = currentUser()", UPDATED_DESC), text)
}

/// Worklogs of the current user between two `yyyy-MM-dd` dates produced by `time::ymd`.
pub fn week_worklogs(first_day: &str, last_day: &str) -> String {
    format!(
        "worklogAuthor = currentUser() AND worklogDate >= \"{first_day}\" AND worklogDate <= \"{last_day}\""
    )
}
