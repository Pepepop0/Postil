//! Builds the block model from pulldown-cmark events.

use pulldown_cmark::{Alignment, Event, Tag, TagEnd};

use super::{Align, Block, Span, SpanStyle, Table, TextBlock, TextKind};

#[derive(Default)]
pub struct Builder {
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
    table: Option<Table>,
    row: Vec<TextBlock>,
    /// Destination and alt text of the image being read.
    image: Option<(String, String)>,
}

impl Builder {
    pub fn finish(mut self) -> Vec<Block> {
        self.flush();
        self.blocks
    }

    pub fn event(&mut self, event: Event) {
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
            Tag::Image { dest_url, .. } => self.image = Some((dest_url.to_string(), String::new())),
            Tag::Table(aligns) => self.start_table(&aligns),
            Tag::TableCell => self.begin(TextKind::Paragraph),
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
            TagEnd::Image => self.end_image(),
            TagEnd::Table => self.end_table(),
            TagEnd::TableHead => self.end_head(),
            TagEnd::TableRow => self.end_row(),
            TagEnd::TableCell => self.end_cell(),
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
        if let Some((_, alt)) = &mut self.image {
            alt.push_str(text);
            return;
        }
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
        // A block starts at its first word: text after an image carries the space before it.
        let text = if block.text.is_empty() {
            text.trim_start()
        } else {
            text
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

    fn start_table(&mut self, aligns: &[Alignment]) {
        self.flush();
        let aligns = aligns.iter().map(|a| match a {
            Alignment::Left => Some(Align::Left),
            Alignment::Center => Some(Align::Center),
            Alignment::Right => Some(Align::Right),
            Alignment::None => None,
        });
        self.table = Some(Table {
            aligns: aligns.collect(),
            ..Table::default()
        });
    }

    fn end_cell(&mut self) {
        let cell = self.current.take().map(finish).unwrap_or_default();
        self.row.push(cell);
    }

    fn end_head(&mut self) {
        let head = std::mem::take(&mut self.row);
        if let Some(table) = &mut self.table {
            table.head = head;
        }
    }

    fn end_row(&mut self) {
        let row = std::mem::take(&mut self.row);
        if let Some(table) = &mut self.table {
            table.rows.push(row);
        }
    }

    fn end_table(&mut self) {
        if let Some(table) = self.table.take() {
            self.blocks.push(Block::Table(table));
        }
    }

    /// An image closes the paragraph before it and stands as a block; inside a table cell it
    /// stays as its alt text.
    fn end_image(&mut self) {
        let Some((path, alt)) = self.image.take() else {
            return;
        };
        if self.table.is_some() {
            self.text(&alt, self.style);
            return;
        }
        self.flush();
        self.blocks.push(Block::Image { alt, path });
    }

    fn end_code(&mut self) {
        if let Some(code) = self.code.take() {
            self.blocks
                .push(Block::Code(code.trim_end_matches('\n').to_string()));
        }
    }

    fn flush(&mut self) {
        let Some(block) = self.current.take().map(finish) else {
            return;
        };
        if !block.text.is_empty() {
            self.blocks.push(Block::Text(block));
        }
    }
}

/// Drops trailing whitespace and the spans that fell out of the text.
fn finish(mut block: TextBlock) -> TextBlock {
    let trimmed = block.text.trim_end().len();
    block.text.truncate(trimmed);
    block.spans.retain_mut(|span| {
        span.range.end = span.range.end.min(trimmed);
        span.range.start < span.range.end
    });
    block
}
