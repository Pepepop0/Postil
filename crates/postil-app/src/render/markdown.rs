//! Markdown to a small block model. Pure: the GPUI side lives in `markdown_view`.

use std::ops::Range;

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Text(TextBlock),
    Code(String),
    Rule,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextKind {
    Paragraph,
    Heading(u8),
    ListItem { depth: usize, marker: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
    for event in Parser::new_ext(source, Options::ENABLE_STRIKETHROUGH) {
        builder.event(event);
    }
    builder.flush();
    builder.blocks
}

#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    current: Option<TextBlock>,
    code: Option<String>,
    style: SpanStyle,
    bold_depth: u32,
    italic_depth: u32,
    strike_depth: u32,
    link: Option<String>,
    /// One entry per open list: the next number for ordered lists, `None` for bullets.
    lists: Vec<Option<u64>>,
    pending_item: Option<TextKind>,
    quote_depth: u32,
}

impl Builder {
    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text, self.style),
            Event::Code(text) => self.text(
                &text,
                SpanStyle {
                    code: true,
                    ..self.style
                },
            ),
            Event::Html(html) | Event::InlineHtml(html) => self.text(&html, self.style),
            Event::SoftBreak => self.text(" ", self.style),
            Event::HardBreak => self.text("\n", self.style),
            Event::Rule => {
                self.flush();
                self.blocks.push(Block::Rule);
            }
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Paragraph | Tag::HtmlBlock => self.begin(TextKind::Paragraph),
            Tag::Heading { level, .. } => self.begin(TextKind::Heading(level as u8)),
            Tag::CodeBlock(_) => {
                self.flush();
                self.pending_item = None;
                self.code = Some(String::new());
            }
            Tag::List(first) => {
                self.flush();
                self.pending_item = None;
                self.lists.push(first);
            }
            Tag::Item => self.start_item(),
            Tag::BlockQuote(_) => {
                self.flush();
                self.quote_depth += 1;
            }
            Tag::Emphasis => self.italic_depth += 1,
            Tag::Strong => self.bold_depth += 1,
            Tag::Strikethrough => self.strike_depth += 1,
            Tag::Link { dest_url, .. } => self.link = Some(dest_url.to_string()),
            _ => {}
        }
        self.refresh_style();
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::Item | TagEnd::HtmlBlock => {
                self.flush()
            }
            TagEnd::CodeBlock => self.end_code(),
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quote_depth = self.quote_depth.saturating_sub(1);
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::Emphasis => self.italic_depth -= 1,
            TagEnd::Strong => self.bold_depth -= 1,
            TagEnd::Strikethrough => self.strike_depth -= 1,
            TagEnd::Link => self.link = None,
            _ => {}
        }
        self.refresh_style();
    }

    fn refresh_style(&mut self) {
        self.style = SpanStyle {
            bold: self.bold_depth > 0,
            italic: self.italic_depth > 0,
            strike: self.strike_depth > 0,
            code: false,
        };
    }

    fn start_item(&mut self) {
        self.flush();
        let depth = self.lists.len().saturating_sub(1);
        let marker = match self.lists.last_mut() {
            Some(Some(next)) => {
                let marker = format!("{next}.");
                *next += 1;
                marker
            }
            _ => "\u{2022}".to_string(),
        };
        self.pending_item = Some(TextKind::ListItem { depth, marker });
    }

    /// Opens a text block; a list item that has not produced text yet claims it instead.
    fn begin(&mut self, kind: TextKind) {
        self.flush();
        let kind = self.pending_item.take().unwrap_or(kind);
        self.current = Some(TextBlock {
            kind,
            quote: self.quote_depth > 0,
            text: String::new(),
            spans: Vec::new(),
        });
    }

    fn text(&mut self, text: &str, style: SpanStyle) {
        if let Some(code) = &mut self.code {
            code.push_str(text);
            return;
        }
        if self.current.is_none() {
            self.begin(TextKind::Paragraph);
        }
        let Some(block) = self.current.as_mut() else {
            return;
        };
        let start = block.text.len();
        block.text.push_str(text);
        if style != SpanStyle::default() || self.link.is_some() {
            block.spans.push(Span {
                range: start..block.text.len(),
                style,
                link: self.link.clone(),
            });
        }
    }

    fn end_code(&mut self) {
        if let Some(code) = self.code.take() {
            self.blocks
                .push(Block::Code(code.trim_end_matches('\n').to_string()));
        }
    }

    fn flush(&mut self) {
        let Some(mut block) = self.current.take() else {
            return;
        };
        let trimmed = block.text.trim_end().len();
        block.text.truncate(trimmed);
        block.spans.retain_mut(|span| {
            span.range.end = span.range.end.min(trimmed);
            span.range.start < span.range.end
        });
        if !block.text.is_empty() {
            self.blocks.push(Block::Text(block));
        }
    }
}
