//! The element that shapes, scrolls and paints the text of a field and feeds the IME.

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    InspectorElementId, LayoutId, PaintQuad, Pixels, ShapedLine, SharedString, Style, TextAlign,
    TextRun, UnderlineStyle, Window, fill, point, px, relative, size,
};

use super::TextField;
use crate::theme;

/// Gap kept between the cursor and the right edge while scrolling.
const CURSOR_MARGIN: f32 = 2.0;

pub struct TextElement {
    pub field: Entity<TextField>,
}

pub struct Prepaint {
    line: ShapedLine,
    selection: Option<PaintQuad>,
    cursor: Option<PaintQuad>,
    scroll: Pixels,
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.size.height = window.line_height().into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepaint {
        let field = self.field.read(cx);
        let line = shape(field, window);
        let masked = field.is_masked();
        let model = field.line();
        let cursor_x = line.x_for_index(model.display_offset(model.cursor(), masked));
        let scroll = scroll_to_cursor(field.scroll(), cursor_x, bounds.size.width);
        let selection = model.selection();
        let top = bounds.top();
        let origin = bounds.left() - scroll;
        let (selection_quad, cursor_quad) = match selection.is_empty() {
            true => {
                let caret = Bounds::new(
                    point(origin + cursor_x, top),
                    size(px(theme::CARET_WIDTH), bounds.size.height),
                );
                (None, Some(fill(caret, theme::caret())))
            }
            false => {
                let x = |offset| origin + line.x_for_index(model.display_offset(offset, masked));
                let span = Bounds::from_corners(
                    point(x(selection.start), top),
                    point(x(selection.end), bounds.bottom()),
                );
                (Some(fill(span, theme::tint(theme::accent(), 0.3))), None)
            }
        };
        Prepaint {
            line,
            selection: selection_quad,
            cursor: cursor_quad,
            scroll,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut Prepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.field.read(cx).focus.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.field.clone()),
            cx,
        );
        let focused = focus.is_focused(window);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if let Some(selection) = prepaint.selection.take() {
                window.paint_quad(selection);
            }
            let origin = point(bounds.left() - prepaint.scroll, bounds.top());
            let painted = prepaint.line.paint(
                origin,
                window.line_height(),
                TextAlign::Left,
                None,
                window,
                cx,
            );
            if let Err(error) = painted {
                eprintln!("postil: text field: cannot paint the line: {error:#}");
            }
            if let Some(cursor) = prepaint.cursor.take().filter(|_| focused) {
                window.paint_quad(cursor);
            }
        });
        let (line, scroll) = (prepaint.line.clone(), prepaint.scroll);
        self.field
            .update(cx, |field, _| field.painted(line, bounds, scroll));
    }
}

/// The scroll offset that keeps the cursor inside a field `width` wide.
fn scroll_to_cursor(scroll: Pixels, cursor_x: Pixels, width: Pixels) -> Pixels {
    let margin = px(CURSOR_MARGIN);
    if cursor_x < scroll {
        return cursor_x;
    }
    if cursor_x - scroll > width - margin {
        return cursor_x - width + margin;
    }
    scroll
}

/// The displayed text (or the placeholder) shaped with the current text style.
fn shape(field: &TextField, window: &Window) -> ShapedLine {
    let style = window.text_style();
    let shown = field.line().display(field.is_masked());
    let (text, color) = match shown.is_empty() {
        true => (field.placeholder().clone(), theme::text_3().into()),
        false => (SharedString::from(shown), style.color),
    };
    let run = TextRun {
        len: text.len(),
        font: style.font(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let runs = match field.marked_display() {
        Some(marked) => marked_runs(&run, marked),
        None => vec![run],
    };
    let font_size = style.font_size.to_pixels(window.rem_size());
    window
        .text_system()
        .shape_line(text, font_size, &runs, None)
}

/// The run split into before, underlined composition and after.
fn marked_runs(run: &TextRun, marked: std::ops::Range<usize>) -> Vec<TextRun> {
    let underline = UnderlineStyle {
        color: Some(run.color),
        thickness: px(1.0),
        wavy: false,
    };
    let parts = [
        (marked.start, None),
        (marked.end - marked.start, Some(underline)),
        (run.len - marked.end, None),
    ];
    parts
        .into_iter()
        .filter(|(len, _)| *len > 0)
        .map(|(len, underline)| TextRun {
            len,
            underline,
            ..run.clone()
        })
        .collect()
}
