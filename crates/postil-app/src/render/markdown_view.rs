//! Renders parsed markdown blocks with GPUI elements.

use gpui::{
    AnyElement, ElementId, FontStyle, FontWeight, HighlightStyle, InteractiveText, IntoElement,
    ParentElement, SharedString, StrikethroughStyle, Styled, StyledText, UnderlineStyle, div, px,
};

use super::link::open_link;
use super::markdown::{Block, SpanStyle, TextBlock, TextKind, parse};
use crate::theme;

/// `scope` makes the element ids unique per markdown component.
pub fn markdown_view(source: &str, scope: &SharedString) -> AnyElement {
    let blocks = parse(source);
    div()
        .flex()
        .flex_col()
        .gap_2()
        .children(
            blocks
                .into_iter()
                .enumerate()
                .map(|(ix, block)| match block {
                    Block::Text(text) => text_block(text, (scope.clone(), ix)),
                    Block::Code(code) => code_block(code),
                    Block::Rule => div().h(px(1.0)).bg(theme::border()).into_any_element(),
                }),
        )
        .into_any_element()
}

fn code_block(code: String) -> AnyElement {
    div()
        .p_2()
        .rounded_md()
        .bg(theme::code_background())
        .font_family(theme::CODE_FONT)
        .child(code)
        .into_any_element()
}

fn text_block(block: TextBlock, id: (SharedString, usize)) -> AnyElement {
    let (size, weight) = match &block.kind {
        TextKind::Heading(level) => (heading_size(*level), FontWeight::BOLD),
        _ => (theme::TEXT_SIZE, FontWeight::NORMAL),
    };
    let marker = match &block.kind {
        TextKind::ListItem { depth, marker } => Some((*depth, marker.clone())),
        _ => None,
    };
    let body = styled_text(block, ElementId::from(id));
    let row = div()
        .flex()
        .flex_row()
        .gap_2()
        .text_size(px(size))
        .font_weight(weight);
    match marker {
        Some((depth, marker)) => row
            .pl(px(depth as f32 * 16.0))
            .child(div().child(marker))
            .child(div().flex_1().child(body))
            .into_any_element(),
        None => row.child(div().flex_1().child(body)).into_any_element(),
    }
}

fn heading_size(level: u8) -> f32 {
    match level {
        1 => 24.0,
        2 => 20.0,
        3 => 17.0,
        _ => theme::TEXT_SIZE,
    }
}

fn styled_text(block: TextBlock, id: ElementId) -> InteractiveText {
    let highlights: Vec<_> = block
        .spans
        .iter()
        .map(|span| {
            (
                span.range.clone(),
                highlight(span.style, span.link.is_some()),
            )
        })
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

fn highlight(style: SpanStyle, linked: bool) -> HighlightStyle {
    HighlightStyle {
        font_weight: style.bold.then_some(FontWeight::BOLD),
        font_style: style.italic.then_some(FontStyle::Italic),
        background_color: style.code.then(|| theme::code_background().into()),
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
