//! Markdown to a small block model. Pure: the GPUI side lives in `markdown_view`.

use std::ops::Range;

use pulldown_cmark::{Options, Parser};

use builder::Builder;

mod builder;
mod cache;

pub use cache::BlockCache;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Text(TextBlock),
    Code(String),
    Rule,
    Image { alt: String, path: String },
    Table(Table),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    /// One per column; `None` is the default (left).
    pub aligns: Vec<Option<Align>>,
    pub head: Vec<TextBlock>,
    pub rows: Vec<Vec<TextBlock>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum TextKind {
    #[default]
    Paragraph,
    Heading(u8),
    ListItem {
        depth: usize,
        marker: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextBlock {
    pub kind: TextKind,
    pub quote: bool,
    pub text: String,
    pub spans: Vec<Span>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpanStyle {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub strike: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub range: Range<usize>,
    pub style: SpanStyle,
    pub link: Option<String>,
}

/// Raw HTML (block or inline) is kept as literal text, never interpreted.
pub fn parse(source: &str) -> Vec<Block> {
    let mut builder = Builder::default();
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
    for event in Parser::new_ext(source, options) {
        builder.event(event);
    }
    builder.finish()
}
