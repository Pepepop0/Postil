//! Atlassian Document Format to Markdown. Lenient: any unexpected shape degrades to text.

use serde_json::Value;

pub const UNSUPPORTED: &str = "[unsupported content]";
const MAX_DEPTH: usize = 24;

/// Converts an ADF document, or a plain string description, to Markdown.
pub fn to_markdown(doc: &Value) -> String {
    match doc {
        Value::String(text) => text.clone(),
        Value::Object(_) if kind(doc) == "doc" => blocks(children(doc), 0),
        Value::Object(_) => block(doc, 0),
        _ => String::new(),
    }
}

fn kind(node: &Value) -> &str {
    node.get("type").and_then(Value::as_str).unwrap_or("")
}

fn children(node: &Value) -> &[Value] {
    node.get("content")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn attr<'a>(node: &'a Value, name: &str) -> Option<&'a str> {
    node.get("attrs")?.get(name)?.as_str()
}

fn blocks(nodes: &[Value], depth: usize) -> String {
    join(nodes.iter().map(|node| block(node, depth)), "\n\n")
}

fn join(parts: impl Iterator<Item = String>, separator: &str) -> String {
    let parts: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
    parts.join(separator)
}

fn block(node: &Value, depth: usize) -> String {
    if depth > MAX_DEPTH {
        return UNSUPPORTED.to_owned();
    }
    match kind(node) {
        "paragraph" => inline(children(node)),
        "heading" => heading(node),
        "bulletList" => list(node, false, depth),
        "orderedList" => list(node, true, depth),
        "codeBlock" => code_block(node),
        "blockquote" => quote(&blocks(children(node), depth + 1)),
        "rule" => "---".to_owned(),
        "text" | "hardBreak" | "mention" | "emoji" | "inlineCard" => {
            inline(std::slice::from_ref(node))
        }
        _ => UNSUPPORTED.to_owned(),
    }
}

fn heading(node: &Value) -> String {
    let level = node
        .pointer("/attrs/level")
        .and_then(Value::as_u64)
        .unwrap_or(1)
        .clamp(1, 6);
    let level = usize::try_from(level).unwrap_or(1);
    format!("{} {}", "#".repeat(level), inline(children(node)))
}

fn list(node: &Value, ordered: bool, depth: usize) -> String {
    let start = node
        .pointer("/attrs/order")
        .and_then(Value::as_u64)
        .unwrap_or(1);
    let items = children(node).iter().zip(0u64..);
    join(
        items.map(|(item, index)| {
            let prefix = if ordered {
                format!("{}. ", start.saturating_add(index))
            } else {
                "- ".to_owned()
            };
            indent(&item_body(item, depth + 1), &prefix)
        }),
        "\n",
    )
}

fn item_body(item: &Value, depth: usize) -> String {
    if kind(item) != "listItem" {
        return UNSUPPORTED.to_owned();
    }
    join(children(item).iter().map(|node| block(node, depth)), "\n")
}

fn indent(body: &str, prefix: &str) -> String {
    let pad = " ".repeat(prefix.len());
    let lines: Vec<String> = body
        .lines()
        .enumerate()
        .map(|(index, line)| match (index, line.is_empty()) {
            (0, _) => format!("{prefix}{line}"),
            (_, true) => String::new(),
            _ => format!("{pad}{line}"),
        })
        .collect();
    if lines.is_empty() {
        return prefix.trim_end().to_owned();
    }
    lines.join("\n")
}

fn code_block(node: &Value) -> String {
    let text: String = children(node)
        .iter()
        .filter_map(|child| child.get("text").and_then(Value::as_str))
        .collect();
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat((longest + 1).max(3));
    let language = attr(node, "language").unwrap_or("");
    format!("{fence}{language}\n{text}\n{fence}")
}

fn quote(body: &str) -> String {
    let lines: Vec<String> = body
        .lines()
        .map(|line| {
            if line.is_empty() {
                ">".to_owned()
            } else {
                format!("> {line}")
            }
        })
        .collect();
    lines.join("\n")
}

fn inline(nodes: &[Value]) -> String {
    nodes.iter().map(inline_node).collect()
}

fn inline_node(node: &Value) -> String {
    match kind(node) {
        "text" => marked(node),
        "hardBreak" => "  \n".to_owned(),
        "mention" => {
            let name = attr(node, "text").unwrap_or("someone");
            format!("@{}", name.trim_start_matches('@'))
        }
        "emoji" => attr(node, "text")
            .or_else(|| attr(node, "shortName"))
            .unwrap_or("")
            .to_owned(),
        "inlineCard" => attr(node, "url").unwrap_or(UNSUPPORTED).to_owned(),
        _ => UNSUPPORTED.to_owned(),
    }
}

/// Wraps the visible part of `text` so surrounding spaces stay outside the markers.
fn wrap(text: &str, open: &str, close: &str) -> String {
    let core = text.trim();
    if core.is_empty() {
        return text.to_owned();
    }
    let start = text.len() - text.trim_start().len();
    let end = start + core.len();
    format!("{}{open}{core}{close}{}", &text[..start], &text[end..])
}

fn marked(node: &Value) -> String {
    let mut text = node
        .get("text")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let marks = node.get("marks").and_then(Value::as_array);
    for mark in marks.into_iter().flatten() {
        text = match kind(mark) {
            "code" => wrap(&text, "`", "`"),
            "strong" => wrap(&text, "**", "**"),
            "em" => wrap(&text, "*", "*"),
            "strike" => wrap(&text, "~~", "~~"),
            "link" => match attr(mark, "href") {
                Some(href) => wrap(&text, "[", &format!("]({href})")),
                None => text,
            },
            _ => text,
        };
    }
    text
}
