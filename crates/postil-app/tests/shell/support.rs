//! Helpers shared by the shell tests: a host view for one widget and an event collector.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyView, App, AppContext, Context, Entity, EventEmitter, IntoElement, ParentElement, Render,
    Styled, TestAppContext, VisualTestContext, Window, div, px,
};

/// Draws `child` in the window's top-left corner, 20 px from the edges.
pub struct Bench {
    child: AnyView,
}

impl Render for Bench {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(20.0)).child(self.child.clone())
    }
}

/// Opens a window showing the entity `build` creates, with the widget key bindings loaded.
pub fn show<V: Render + 'static>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut Context<V>) -> V,
) -> (Entity<V>, &mut VisualTestContext) {
    cx.update(postil_app::widgets::bind_keys);
    let mut child = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| build(window, cx));
        child = Some(view.clone());
        Bench { child: view.into() }
    });
    // Focus events are only delivered to an active window.
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (child.expect("the bench built the widget"), cx)
}

/// Every event `entity` emits from now on.
pub fn collect<T, E>(cx: &mut VisualTestContext, entity: &Entity<T>) -> Rc<RefCell<Vec<E>>>
where
    T: EventEmitter<E> + 'static,
    E: Clone + 'static,
{
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    cx.update(|_, cx: &mut App| {
        cx.subscribe(entity, move |_, event: &E, _| {
            sink.borrow_mut().push(event.clone())
        })
        .detach();
    });
    events
}
