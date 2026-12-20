use gpui::{
    AppContext, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    Modifiers, ParentElement, Render, Styled, TestAppContext, Window, div, point, px,
};
use postil_app::widgets::{Dialog, DialogClosed};

struct Content;

impl Render for Content {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

/// An app view with something focusable under the dialog.
struct Host {
    underneath: FocusHandle,
    dialog: Option<Entity<Dialog>>,
    closed: usize,
}

impl Host {
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = cx.new(|_| Content);
        let dialog = cx.new(|cx| Dialog::new(content, (400.0, 300.0), window, cx));
        cx.subscribe(&dialog, |host, _, _: &DialogClosed, cx| {
            host.dialog = None;
            host.closed += 1;
            cx.notify();
        })
        .detach();
        self.dialog = Some(dialog);
        cx.notify();
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("underneath")
                    .track_focus(&self.underneath)
                    .size_full(),
            )
            .children(self.dialog.clone())
    }
}

fn host(cx: &mut TestAppContext) -> (Entity<Host>, &mut gpui::VisualTestContext) {
    let (host, cx) = cx.add_window_view(|_, cx| Host {
        underneath: cx.focus_handle(),
        dialog: None,
        closed: 0,
    });
    cx.update(|window, cx| {
        let underneath = host.read(cx).underneath.clone();
        window.focus(&underneath, cx);
    });
    (host, cx)
}

fn open(host: &Entity<Host>, cx: &mut gpui::VisualTestContext) {
    host.update_in(cx, |host, window, cx| host.open(window, cx));
    cx.run_until_parked();
}

fn closed(host: &Entity<Host>, cx: &mut gpui::VisualTestContext) -> usize {
    host.read_with(cx, |host, _| host.closed)
}

#[gpui::test]
fn esc_and_outside_click_close(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    open(&host, cx);
    assert!(host.read_with(cx, |h, _| h.dialog.is_some()));

    // A click inside the panel keeps it open.
    let size = cx.update(|window, _| window.viewport_size());
    let center = point(size.width / 2.0, size.height / 2.0);
    cx.simulate_click(center, Modifiers::none());
    assert_eq!(closed(&host, cx), 0);

    cx.simulate_keystrokes("escape");
    assert_eq!(closed(&host, cx), 1);
    assert!(host.read_with(cx, |h, _| h.dialog.is_none()));

    // Reopened, a click on the dimmed backdrop closes it.
    open(&host, cx);
    cx.simulate_click(point(px(5.0), px(5.0)), Modifiers::none());
    assert_eq!(closed(&host, cx), 2);
    assert!(host.read_with(cx, |h, _| h.dialog.is_none()));
}

#[gpui::test]
fn restores_previous_focus(cx: &mut TestAppContext) {
    let (host, cx) = host(cx);
    let underneath = host.read_with(cx, |h, _| h.underneath.clone());
    assert!(cx.update(|window, _| underneath.is_focused(window)));

    open(&host, cx);
    assert!(
        !cx.update(|window, _| underneath.is_focused(window)),
        "the dialog takes the focus"
    );
    let dialog = host.read_with(cx, |h, _| h.dialog.clone().unwrap());
    let dialog_focus = cx.update(|_, cx| dialog.focus_handle(cx));
    assert!(cx.update(|window, _| dialog_focus.is_focused(window)));

    cx.simulate_keystrokes("escape");
    assert!(cx.update(|window, _| underneath.is_focused(window)));

    // Closing with a click on the backdrop gives it back too.
    open(&host, cx);
    cx.simulate_click(point(px(5.0), px(5.0)), Modifiers::none());
    assert!(cx.update(|window, _| underneath.is_focused(window)));
}
