//! A thin vertical scrollbar thumb drawn over a scroll area, draggable.
//!
//! Put it as an absolutely positioned child of the element that tracks `handle`.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId, Hsla, InspectorElementId,
    LayoutId, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Position, ScrollHandle,
    Style, Window, fill, point, px, size,
};

use crate::theme;

/// Width of the strip that takes the pointer.
const TRACK_WIDTH: f32 = 10.0;
const THUMB_WIDTH: f32 = 6.0;
const EDGE_GAP: f32 = 2.0;
const MIN_THUMB: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thumb {
    /// Distance from the track start.
    pub start: f32,
    pub len: f32,
}

/// The thumb for a track of `track` px over content `max_offset` taller than the `viewport`
/// that is scrolled by `scrolled` px; `None` when everything fits.
pub fn thumb_for(track: f32, viewport: f32, max_offset: f32, scrolled: f32) -> Option<Thumb> {
    if max_offset <= 0.0 || track <= 0.0 || viewport <= 0.0 {
        return None;
    }
    let content = viewport + max_offset;
    let len = (track * viewport / content).clamp(MIN_THUMB.min(track), track);
    let progress = (scrolled / max_offset).clamp(0.0, 1.0);
    Some(Thumb {
        start: (track - len) * progress,
        len,
    })
}

/// The scroll amount (0 to `max_offset`) for a thumb whose top is `thumb_start` from the track start.
pub fn offset_for_thumb(track: f32, thumb_len: f32, max_offset: f32, thumb_start: f32) -> f32 {
    let travel = track - thumb_len;
    if travel <= 0.0 {
        return 0.0;
    }
    (thumb_start / travel).clamp(0.0, 1.0) * max_offset
}

pub fn scrollbar(id: impl Into<ElementId>, handle: &ScrollHandle) -> Scrollbar {
    Scrollbar {
        id: id.into(),
        handle: handle.clone(),
    }
}

pub struct Scrollbar {
    id: ElementId,
    handle: ScrollHandle,
}

/// Where the pointer grabbed the thumb, while a drag is on.
type Grab = Rc<Cell<Option<f32>>>;

pub struct Painted {
    thumb: Option<Bounds<Pixels>>,
    track: Bounds<Pixels>,
}

impl Scrollbar {
    fn thumb_bounds(&self, track: Bounds<Pixels>) -> Option<Bounds<Pixels>> {
        let viewport = f32::from(self.handle.bounds().size.height);
        let max = f32::from(self.handle.max_offset().y);
        let scrolled = -f32::from(self.handle.offset().y);
        let thumb = thumb_for(f32::from(track.size.height), viewport, max, scrolled)?;
        let left = track.right() - px(THUMB_WIDTH + EDGE_GAP);
        Some(Bounds::new(
            point(left, track.top() + px(thumb.start)),
            size(px(THUMB_WIDTH), px(thumb.len)),
        ))
    }
}

impl Element for Scrollbar {
    type RequestLayoutState = ();
    type PrepaintState = Painted;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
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
        let mut style = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        style.inset.top = px(0.0).into();
        style.inset.bottom = px(0.0).into();
        style.inset.right = px(0.0).into();
        style.size.width = px(TRACK_WIDTH).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut Window,
        _: &mut App,
    ) -> Painted {
        Painted {
            thumb: self.thumb_bounds(bounds),
            track: bounds,
        }
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        painted: &mut Painted,
        window: &mut Window,
        _: &mut App,
    ) {
        let Some(thumb) = painted.thumb else {
            return;
        };
        let Some(id) = id else {
            return;
        };
        let grab: Grab = window.with_element_state(id, |state: Option<Grab>, _| {
            let grab = state.unwrap_or_default();
            (grab.clone(), grab)
        });
        let hovered = thumb.contains(&window.mouse_position());
        window.paint_quad(
            fill(thumb, thumb_color(hovered || grab.get().is_some()))
                .corner_radii(px(THUMB_WIDTH / 2.0)),
        );
        self.listen(painted.track, thumb, grab, window);
    }
}

impl Scrollbar {
    fn listen(
        &self,
        track: Bounds<Pixels>,
        thumb: Bounds<Pixels>,
        grab: Grab,
        window: &mut Window,
    ) {
        let press = grab.clone();
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || !track.contains(&event.position) {
                return;
            }
            let held = match thumb.contains(&event.position) {
                true => event.position.y - thumb.top(),
                false => thumb.size.height / 2.0,
            };
            press.set(Some(f32::from(held)));
            window.refresh();
            cx.stop_propagation();
        });
        let handle = self.handle.clone();
        let moving = grab.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, _| {
            let Some(held) = moving.get().filter(|_| phase == DispatchPhase::Capture) else {
                return;
            };
            drag_to(&handle, track, thumb, event.position, held);
            window.refresh();
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _| {
            if phase == DispatchPhase::Capture && grab.take().is_some() {
                window.refresh();
            }
        });
    }
}

fn drag_to(
    handle: &ScrollHandle,
    track: Bounds<Pixels>,
    thumb: Bounds<Pixels>,
    at: Point<Pixels>,
    held: f32,
) {
    let start = f32::from(at.y - track.top()) - held;
    let scrolled = offset_for_thumb(
        f32::from(track.size.height),
        f32::from(thumb.size.height),
        f32::from(handle.max_offset().y),
        start,
    );
    handle.set_offset(point(handle.offset().x, px(-scrolled)));
}

fn thumb_color(active: bool) -> Hsla {
    match active {
        true => theme::tint(theme::text_1(), 0.35),
        false => theme::tint(theme::text_1(), 0.18),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_thumb_when_the_content_fits() {
        assert_eq!(thumb_for(200.0, 200.0, 0.0, 0.0), None);
    }

    #[test]
    fn thumb_length_follows_the_visible_share_and_never_vanishes() {
        let half = thumb_for(200.0, 100.0, 100.0, 0.0).unwrap();
        assert_eq!(half.len, 100.0);
        let tiny = thumb_for(200.0, 100.0, 100_000.0, 0.0).unwrap();
        assert_eq!(tiny.len, MIN_THUMB);
    }

    #[test]
    fn thumb_reaches_both_ends_of_the_track() {
        assert_eq!(thumb_for(200.0, 100.0, 100.0, 0.0).unwrap().start, 0.0);
        let end = thumb_for(200.0, 100.0, 100.0, 100.0).unwrap();
        assert_eq!(end.start + end.len, 200.0);
        let past = thumb_for(200.0, 100.0, 100.0, 500.0).unwrap();
        assert_eq!(past.start + past.len, 200.0, "overscroll is clamped");
    }

    #[test]
    fn dragging_the_thumb_is_the_inverse_of_drawing_it() {
        let (track, viewport, max) = (300.0, 120.0, 480.0);
        for scrolled in [0.0, 120.0, 333.0, 480.0] {
            let thumb = thumb_for(track, viewport, max, scrolled).unwrap();
            let back = offset_for_thumb(track, thumb.len, max, thumb.start);
            assert!((back - scrolled).abs() < 0.001, "{back} != {scrolled}");
        }
        assert_eq!(offset_for_thumb(300.0, 100.0, 480.0, -50.0), 0.0);
        assert_eq!(offset_for_thumb(300.0, 100.0, 480.0, 999.0), 480.0);
    }
}
