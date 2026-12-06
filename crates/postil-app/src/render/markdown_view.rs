//! Renders parsed markdown blocks with GPUI elements.

use gpui::{
    AnyElement, Div, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText,
    IntoElement, ParentElement, SharedString, StrikethroughStyle, Styled, StyledText,
    UnderlineStyle, div, px,
};

use super::link::open_link;
use super::markdown::{Block, Span, TextBlock, TextKind, parse};
use crate::theme;

/// `scope` makes the element ids unique per markdown component.
pub fn markdown_view(source: &str, scope: &SharedString) -> AnyElement {
    let blocks = parse(source);
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .children(blocks.into_iter().enumerate().map(|(ix, block)| {
            match block {
                Block::Text(text) => text_block(text, (scope.clone(), ix)),
                Block::Code(code) => code_block(code),
                Block::Rule => div()
                    .h(px(1.0))
                    .my_2()
                    .bg(theme::hairline())
                    .into_any_element(),
            }
        }))
        .into_any_element()
}

fn code_block(code: String) -> AnyElement {
    div()
        .px(px(10.0))
        .py(px(8.0))
        .rounded(px(theme::RADIUS_CONTROL))
        .bg(theme::code_block())
        .font_family(theme::CODE_FONT)
        .child(code)
        .into_any_element()
}

/// Heading scale over the body size, weight, and the space above and below.
fn heading_style(level: u8) -> (f32, FontWeight, f32, f32) {
    match level {
        1 => (1.75, theme::WEIGHT_EXTRA_BOLD, 14.0, 6.0),
        2 => (1.45, theme::WEIGHT_HEADING_2, 12.0, 4.0),
        3 => (1.22, theme::WEIGHT_BOLD, 8.0, 2.0),
        _ => (1.06, theme::WEIGHT_BOLD, 6.0, 0.0),
    }
}

fn text_block(block: TextBlock, id: (SharedString, usize)) -> AnyElement {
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

fn styled_text(block: TextBlock, id: ElementId) -> InteractiveText {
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
    InteractiveText::new(id, StyledText::new(block.text).with_highlights(highlights))
        .on_click(ranges, move |ix, _, cx| open_link(&links[ix].1, cx))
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
