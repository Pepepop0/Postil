//! The platform text input protocol (IME, dictation, on-screen keyboards) for the field.

use std::ops::Range;

use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window, point};

use super::TextField;

impl TextField {
    /// Typed text is one line: newlines become spaces.
    fn single_line(text: &str) -> String {
        text.replace(['\r', '\n'], " ")
    }

    fn x_range(&self, range: &Range<usize>) -> Option<(Pixels, Pixels)> {
        let shaped = self.shaped.as_ref()?;
        let at = |offset| self.line.display_offset(offset, self.masked);
        Some((
            shaped.x_for_index(at(range.start)),
            shaped.x_for_index(at(range.end)),
        ))
    }
}

impl EntityInputHandler for TextField {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.line.range_from_utf16(&range_utf16);
        actual_range.replace(self.line.range_to_utf16(&range));
        Some(self.line.text()[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.line.range_to_utf16(&self.line.selection()),
            reversed: self.line.reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let marked = self.line.marked()?;
        Some(self.line.range_to_utf16(&marked))
    }

    fn unmark_text(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.line.unmark();
        window.notify_text_input_changed(&self.focus);
        cx.notify();
    }

    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.line.utf16_len())
    }

    fn set_selected_text_range(
        &mut self,
        range_utf16: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.line.set_selection_utf16(range_utf16);
        self.selection_changed(window, cx);
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16.map(|range| self.line.range_from_utf16(&range));
        self.line.insert(range, &Self::single_line(new_text));
        self.text_changed(window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_range_utf16: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16.map(|range| self.line.range_from_utf16(&range));
        let text = Self::single_line(new_text);
        self.line
            .replace_and_mark(range, &text, new_selected_range_utf16);
        self.text_changed(window, cx);
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.line.range_from_utf16(&range_utf16);
        let (start, end) = self.x_range(&range)?;
        let origin = bounds.left() - self.scroll;
        Some(Bounds::from_corners(
            point(origin + start, bounds.top()),
            point(origin + end, bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let inside = self.bounds?.contains(&position);
        inside.then(|| self.line.offset_to_utf16(self.offset_at(position)))
    }
}
