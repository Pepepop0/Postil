//! One editor line as an element: styled text, selection and caret painted from its layout.

use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, Bounds, Div, FontStyle, HighlightStyle, IntoElement, ParentElement, Pixels, Rgba,
    StrikethroughStyle, Styled, StyledText, TextLayout, UnderlineStyle, Window, canvas, div, fill,
    point, px, size,
};

use super::layout::{LineHit, Shared};
use super::style::{LineKind, LineStyle, Look, Projection, StyleCache};
use crate::render::images::{ImageStore, image_view};
use crate::render::markdown_view::heading_style;
use crate::theme;

/// What every line of a frame needs to know.
pub struct Frame<'a> {
    pub text: &'a str,
    /// `None` for plain fields: no live styling.
    pub styles: Option<&'a StyleCache>,
    pub selection: Range<usize>,
    /// The caret, only while the editor has focus.
    pub caret: Option<usize>,
    pub images: Option<&'a ImageStore>,
    pub shared: &'a Rc<Shared>,
    pub placeholder: &'a str,
}

/// Width of the mark drawn for a selected line break.
const BREAK_MARK: f32 = 6.0;

pub fn dim() -> Rgba {
    theme::tint(theme::text(), 0.34)
}

pub fn selection_color() -> Rgba {
    theme::tint(theme::accent(), 0.35)
}

fn done_color() -> Rgba {
    theme::tint(theme::text(), 0.45)
}

fn highlight(look: Look) -> HighlightStyle {
    let color = if look.marker {
        Some(dim())
    } else if look.list_marker {
        Some(theme::list_marker())
    } else if look.done {
        Some(done_color())
    } else if look.link {
        Some(theme::accent())
    } else {
        None
    };
    HighlightStyle {
        color: color.map(Into::into),
        font_weight: (look.bold || look.list_marker).then_some(theme::WEIGHT_BOLD),
        font_style: look.italic.then_some(FontStyle::Italic),
        background_color: look.code.then(|| theme::code_inline().into()),
        underline: look.link.then(|| UnderlineStyle {
            thickness: px(1.0),
            color: Some(theme::accent().into()),
            wavy: false,
        }),
        strikethrough: (look.strike || look.done).then(|| StrikethroughStyle {
            thickness: px(1.0),
            color: None,
        }),
        fade_out: None,
    }
}

fn chrome(kind: &LineKind, base: Div) -> Div {
    match kind {
        LineKind::Heading(level) => {
            let (scale, weight, above, _) = heading_style(*level);
            base.mt(px(above))
                .text_size(px(theme::EDITOR_TEXT_SIZE * scale))
                .font_weight(weight)
        }
        LineKind::Quote => base
            .pl(px(8.0))
            .border_l_2()
            .border_color(theme::quote_rule())
            .italic()
            .text_color(theme::quote_text()),
        LineKind::Fence | LineKind::Code => base
            .px(px(8.0))
            .bg(theme::code_block())
            .font_family(theme::CODE_FONT),
        LineKind::Table => base.font_family(theme::CODE_FONT),
        _ => base,
    }
}

pub fn line_element(frame: &Frame, index: usize, start: usize, text: &str) -> AnyElement {
    let plain = LineStyle {
        kind: LineKind::Plain,
        spans: Vec::new(),
    };
    let style = frame
        .styles
        .and_then(|s| s.lines.get(index))
        .unwrap_or(&plain);
    let caret = frame
        .caret
        .filter(|c| (start..=start + text.len()).contains(c));
    let image = picture(frame, style, caret);
    let projection = line_projection(frame, (index, text), style, (caret, image.is_some()));
    let (styled, placeholder) = styled_text(frame, &projection);
    let layout = styled.layout().clone();
    let hit = Probe {
        shared: frame.shared.clone(),
        layout: layout.clone(),
        projection: projection.clone(),
        start,
        len: text.len(),
        selection: selection_in(&frame.selection, start, text.len()),
    };
    let row = div().w_full().child(styled);
    let row = match image {
        Some(_) => row.h(px(1.0)).overflow_hidden(),
        None => row,
    };
    let row = if placeholder {
        row.text_color(theme::faint())
    } else {
        row
    };
    let caret_display = caret.map(|c| projection.to_display(c - start));
    let body = div()
        .relative()
        .w_full()
        .flex_none()
        .child(probe_canvas(hit))
        .children(image.map(|(alt, path)| image_view(frame.images, alt, path)))
        .child(row)
        .child(caret_mark(frame.shared.clone(), layout, caret_display));
    chrome(&style.kind, body).into_any_element()
}

/// The projection of a line: cached for lines off the caret, rebuilt for the caret line.
fn line_projection(
    frame: &Frame,
    (index, text): (usize, &str),
    style: &LineStyle,
    (caret, picture): (Option<usize>, bool),
) -> Rc<Projection> {
    if picture {
        return Rc::new(Projection::hide_all(text));
    }
    let cached = frame
        .styles
        .filter(|_| caret.is_none())
        .and_then(|styles| styles.hidden(index, text));
    cached.unwrap_or_else(|| Rc::new(style.project(text, true)))
}

/// The alt text and path of an image line drawn as a picture: not under the caret, with a store.
fn picture<'a>(
    frame: &Frame,
    style: &'a LineStyle,
    caret: Option<usize>,
) -> Option<(&'a String, &'a String)> {
    match &style.kind {
        LineKind::Image { alt, path } if caret.is_none() && frame.images.is_some() => {
            Some((alt, path))
        }
        _ => None,
    }
}

/// The styled text of a line and whether it shows the placeholder instead of the text.
fn styled_text(frame: &Frame, projection: &Projection) -> (StyledText, bool) {
    let placeholder = frame.text.is_empty() && !frame.placeholder.is_empty();
    let shown = match (placeholder, projection.text.is_empty()) {
        (true, _) => frame.placeholder.to_string(),
        (false, true) => " ".to_string(),
        (false, false) => projection.text.clone(),
    };
    let runs = projection
        .runs
        .iter()
        .filter(|(range, _)| !range.is_empty())
        .map(|(range, look)| (range.clone(), highlight(*look)))
        .collect::<Vec<_>>();
    (StyledText::new(shown).with_highlights(runs), placeholder)
}

/// The part of `selection` inside a line, relative to it, and whether it goes past the end.
fn selection_in(
    selection: &Range<usize>,
    start: usize,
    len: usize,
) -> Option<(Range<usize>, bool)> {
    let from = selection.start.max(start);
    let to = selection.end.min(start + len);
    let past_end = selection.end > start + len;
    (from <= to && selection.end > start && (from < to || past_end))
        .then(|| (from - start..to - start, past_end))
}

struct Probe {
    shared: Rc<Shared>,
    layout: TextLayout,
    projection: Rc<Projection>,
    start: usize,
    len: usize,
    selection: Option<(Range<usize>, bool)>,
}

/// Records the line for hit testing and paints its selection under the text.
fn probe_canvas(probe: Probe) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            if let Some((range, past_end)) = &probe.selection {
                let shown = probe.projection.to_display(range.start)
                    ..probe.projection.to_display(range.end);
                paint_selection(window, &probe.layout, bounds, shown, *past_end);
            }
            probe.shared.hits.borrow_mut().push(LineHit {
                start: probe.start,
                len: probe.len,
                bounds,
                layout: probe.layout,
                projection: probe.projection,
            });
        },
    )
    .absolute()
    .size_full()
}

fn paint_selection(
    window: &mut Window,
    layout: &TextLayout,
    bounds: Bounds<Pixels>,
    shown: Range<usize>,
    past_end: bool,
) {
    let (Some(from), Some(to)) = (
        layout.position_for_index(shown.start),
        layout.position_for_index(shown.end),
    ) else {
        return;
    };
    let height = layout.line_height();
    let tail = px(if past_end { BREAK_MARK } else { 0.0 });
    let rows = ((to.y - from.y) / height).round() as i32;
    for row in 0..=rows.max(0) {
        let top = from.y + height * row as f32;
        let left = if row == 0 { from.x } else { bounds.left() };
        let right = if row == rows {
            to.x + tail
        } else {
            bounds.right()
        };
        let rect = Bounds::new(point(left, top), size(right - left, height));
        window.paint_quad(fill(rect, selection_color()));
    }
}

/// The caret bar of the caret line; also scrolls it into view when asked to.
fn caret_mark(shared: Rc<Shared>, layout: TextLayout, caret: Option<usize>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let Some(index) = caret else {
                return;
            };
            let Some(origin) = layout.position_for_index(index) else {
                return;
            };
            let bar = Bounds::new(origin, size(px(theme::CARET_WIDTH), layout.line_height()));
            window.paint_quad(fill(bar, theme::caret()));
            if shared.reveal.take() {
                shared.reveal_caret(bar, window);
            }
        },
    )
    .absolute()
    .size_full()
}
