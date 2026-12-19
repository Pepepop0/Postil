//! Renders parsed markdown blocks with GPUI elements.

use gpui::{
    AnyElement, Div, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText,
    IntoElement, ParentElement, SharedString, StrikethroughStyle, Styled, StyledText,
    UnderlineStyle, div, px,
};

use super::images::{ImageBlock, ImageStore, image_view};
use super::link::open_link;
use super::markdown::{Align, Block, BlockCache, Span, Table, TextBlock, TextKind};
use crate::theme;

thread_local! {
    /// The UI runs on one thread; every markdown component shares this cache.
    static BLOCKS: BlockCache = BlockCache::default();
}

/// `scope` makes the element ids unique per markdown component. Images are drawn only
/// with a store; without one their alt text shows.
pub fn markdown_view(
    source: &str,
    scope: &SharedString,
    images: Option<&ImageStore>,
) -> AnyElement {
    let blocks = BLOCKS.with(|cache| cache.blocks(source));
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .children(blocks.iter().enumerate().map(|(ix, block)| {
            match block {
                Block::Text(text) => text_block(text, (scope.clone(), ix)),
                Block::Code(code) => code_block(code),
                Block::Image { alt, path } => image_block(images, (scope, ix), alt, path),
                Block::Table(table) => table_block(table, scope, ix),
                Block::Rule => div()
                    .h(px(1.0))
                    .my_2()
                    .bg(theme::hairline())
                    .into_any_element(),
            }
        }))
        .into_any_element()
}

/// An image with its menu when there is a store to read it from.
fn image_block(
    images: Option<&ImageStore>,
    (scope, ix): (&SharedString, usize),
    alt: &str,
    path: &str,
) -> AnyElement {
    let Some(store) = images else {
        return image_view(None, alt, path);
    };
    ImageBlock {
        id: format!("{scope}/{ix}/image").into(),
        store: store.clone(),
        alt: alt.to_string(),
        path: path.to_string(),
    }
    .into_any_element()
}

fn table_block(table: &Table, scope: &SharedString, ix: usize) -> AnyElement {
    let Table { aligns, head, rows } = table;
    let all = std::iter::once((true, head)).chain(rows.iter().map(|row| (false, row)));
    div()
        .flex()
        .flex_col()
        .rounded(px(theme::RADIUS_CONTROL))
        .border_1()
        .border_color(theme::border())
        .overflow_hidden()
        .children(all.enumerate().map(|(row, (header, cells))| {
            let id = format!("{scope}/{ix}/{row}");
            table_row(cells, aligns, header, &id)
        }))
        .into_any_element()
}

fn table_row(cells: &[TextBlock], aligns: &[Option<Align>], header: bool, id: &str) -> Div {
    let row = div()
        .flex()
        .flex_row()
        .border_b_1()
        .border_color(theme::hairline());
    let row = if header {
        row.bg(theme::hover()).font_weight(theme::WEIGHT_BOLD)
    } else {
        row
    };
    row.children(cells.iter().enumerate().map(|(col, cell)| {
        let cell_id = ElementId::from(SharedString::from(format!("{id}/{col}")));
        let aligned = div().flex_1().min_w_0().px(px(8.0)).py(px(4.0));
        let aligned = match aligns.get(col).copied().flatten() {
            Some(Align::Center) => aligned.text_center(),
            Some(Align::Right) => aligned.text_right(),
            _ => aligned,
        };
        aligned.child(styled_text(cell, cell_id))
    }))
}

fn code_block(code: &str) -> AnyElement {
    div()
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(theme::RADIUS_CONTROL))
        .bg(theme::code_block())
        .font_family(theme::CODE_FONT)
        .child(code.to_string())
        .into_any_element()
}

/// Heading scale over the body size, weight, and the space above and below.
pub(super) fn heading_style(level: u8) -> (f32, FontWeight, f32, f32) {
    match level {
        1 => (1.75, theme::WEIGHT_EXTRA_BOLD, 14.0, 6.0),
        2 => (1.45, theme::WEIGHT_HEADING_2, 12.0, 4.0),
        3 => (1.22, theme::WEIGHT_BOLD, 8.0, 2.0),
        _ => (1.06, theme::WEIGHT_BOLD, 6.0, 0.0),
    }
}

fn text_block(block: &TextBlock, id: (SharedString, usize)) -> AnyElement {
    let quote = block.quote;
    let marker = match &block.kind {
        TextKind::ListItem { depth, marker } => Some((*depth, marker.clone())),
        _ => None,
    };
    let row = match &block.kind {
        TextKind::Heading(level) => heading_row(*level),
        _ => div().flex().flex_row().gap_2(),
    };
    let body = div()
        .flex_1()
        .child(styled_text(block, ElementId::from(id)));
    let row = match marker {
        Some((depth, marker)) => row
            .pl(px(depth as f32 * 16.0))
            .child(
                div()
                    .font_weight(theme::WEIGHT_BOLD)
                    .text_color(theme::list_marker())
                    .child(marker),
            )
            .child(body),
        None => row.child(body),
    };
    if quote {
        return quote_row(row);
    }
    row.into_any_element()
}

fn heading_row(level: u8) -> Div {
    let (scale, weight, above, below) = heading_style(level);
    div()
        .flex()
        .flex_row()
        .gap_2()
        .mt(px(above))
        .mb(px(below))
        .text_size(px(theme::TEXT_SIZE * scale))
        .font_weight(weight)
}

fn quote_row(row: Div) -> AnyElement {
    div()
        .flex()
        .flex_row()
        .child(div().w(px(2.0)).flex_shrink_0().bg(theme::quote_rule()))
        .child(
            div()
                .flex_1()
                .pl_2()
                .italic()
                .text_color(theme::quote_text())
                .child(row),
        )
        .into_any_element()
}

fn styled_text(block: &TextBlock, id: ElementId) -> InteractiveText {
    let highlights: Vec<_> = block
        .spans
        .iter()
        .map(|span| (span.range.clone(), highlight(span)))
        .collect();
    let links: Vec<_> = block
        .spans
        .iter()
        .filter_map(|span| Some((span.range.clone(), span.link.clone()?)))
        .collect();
    let ranges = links.iter().map(|(range, _)| range.clone()).collect();
    let text = StyledText::new(block.text.clone()).with_highlights(highlights);
    InteractiveText::new(id, text).on_click(ranges, move |ix, _, cx| open_link(&links[ix].1, cx))
}

fn highlight(span: &Span) -> HighlightStyle {
    let (style, linked) = (span.style, span.link.is_some());
    HighlightStyle {
        font_weight: style.bold.then_some(theme::WEIGHT_BOLD),
        font_style: style.italic.then_some(FontStyle::Italic),
        background_color: style.code.then(|| theme::code_inline().into()),
        color: linked.then(|| theme::accent().into()),
        underline: linked.then(|| UnderlineStyle {
            thickness: px(1.0),
            color: Some(theme::accent().into()),
            wavy: false,
        }),
        strikethrough: style.strike.then(|| StrikethroughStyle {
            thickness: px(1.0),
            color: None,
        }),
        fade_out: None,
    }
}
