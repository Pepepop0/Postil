//! The right-click menu of an image: the popup, the actions every menu shares and the
//! reading-mode image that owns its own menu state.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClipboardItem, ElementId, InteractiveElement, IntoElement, MouseButton,
    MouseDownEvent, ParentElement, Pixels, Point, RenderOnce, SharedString,
    StatefulInteractiveElement, Styled, Window, anchored, deferred, div, px,
};

use super::{ImageStore, Lookup, image_view};
use crate::theme;

pub type Action = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct MenuEntry {
    pub label: SharedString,
    pub run: Action,
}

impl MenuEntry {
    pub fn new(label: &'static str, run: Action) -> Self {
        Self {
            label: label.into(),
            run,
        }
    }
}

/// "Abrir": opens the image in the desktop viewer; a failure is reported on stderr.
pub fn open_action(store: &ImageStore, path: &str) -> Action {
    let (store, path) = (store.clone(), path.to_string());
    Rc::new(move |_, _| {
        if let Err(message) = store.open(&path) {
            eprintln!("postil: {message}");
        }
    })
}

/// "Copiar imagem": puts the picture on the clipboard.
pub fn copy_action(store: &ImageStore, path: &str) -> Action {
    let (store, path) = (store.clone(), path.to_string());
    Rc::new(move |_, cx| {
        if let Lookup::Ready(image) = store.lookup(&path) {
            cx.write_to_clipboard(ClipboardItem::new_image(&image));
        }
    })
}

/// The entries every image menu starts with.
pub fn viewer_entries(store: &ImageStore, path: &str) -> Vec<MenuEntry> {
    vec![
        MenuEntry::new("Abrir", open_action(store, path)),
        MenuEntry::new("Copiar imagem", copy_action(store, path)),
    ]
}

/// The popup at a window position. Choosing an entry runs it and then `close`; a press
/// outside only closes.
pub fn popup(
    id: SharedString,
    position: Point<Pixels>,
    entries: Vec<MenuEntry>,
    close: Action,
) -> AnyElement {
    let outside = close.clone();
    let menu_id = id.clone();
    let rows = entries.into_iter().enumerate().map(|(ix, entry)| {
        let close = close.clone();
        div()
            .id((id.clone(), ix))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(theme::RADIUS_CONTROL))
            .text_size(px(theme::TEXT_SIZE))
            .cursor_pointer()
            .hover(|style| style.bg(theme::hover()))
            .on_click(move |_, window, cx| {
                (entry.run)(window, cx);
                close(window, cx);
            })
            .child(entry.label)
    });
    let menu = div()
        .id(menu_id)
        .w(px(theme::MENU_WIDTH))
        .p(px(4.0))
        .flex()
        .flex_col()
        .rounded(px(theme::RADIUS_CARD))
        .bg(theme::menu_background())
        .border_1()
        .border_color(theme::border())
        .text_color(theme::text())
        .on_mouse_down_out(move |_: &MouseDownEvent, window, cx| outside(window, cx))
        .children(rows);
    deferred(anchored().position(position).child(menu)).into_any_element()
}

/// An image of reading mode: Open and Copy on right click.
#[derive(IntoElement)]
pub struct ImageBlock {
    pub id: SharedString,
    pub store: ImageStore,
    pub alt: String,
    pub path: String,
}

impl RenderOnce for ImageBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = ElementId::from(SharedString::from(format!("{}/menu", self.id)));
        let open = window.use_keyed_state(key, cx, |_, _| None::<Point<Pixels>>);
        let at = *open.read(cx);
        let setter = open.clone();
        let close: Action = Rc::new(move |_, cx| setter.update(cx, |at, cx| set(at, None, cx)));
        let picture = image_view(Some(&self.store), &self.alt, &self.path);
        let menu = at.map(|position| {
            let entries = viewer_entries(&self.store, &self.path);
            popup(
                format!("{}/popup", self.id).into(),
                position,
                entries,
                close,
            )
        });
        div()
            .id(self.id)
            .on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
                open.update(cx, |at, cx| set(at, Some(event.position), cx));
            })
            .child(picture)
            .children(menu)
    }
}

fn set(
    at: &mut Option<Point<Pixels>>,
    value: Option<Point<Pixels>>,
    cx: &mut gpui::Context<Option<Point<Pixels>>>,
) {
    *at = value;
    cx.notify();
}
