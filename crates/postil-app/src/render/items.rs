//! The `Items` component: colored rows with click, context menu and drag and drop.

use gpui::{
    AnyElement, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Rgba,
    SharedString, StatefulInteractiveElement, Styled, div, px,
};
use postil_host::{Checkbox, ColorStyle, DropPosition, Event, Item, ItemsSpec};

use super::components::BodyCtx;
use super::link::open_link;
use super::rowdrag::with_drag;
use super::sink::MenuRequest;
use crate::theme::{self, RowLines};

/// Fixed so that a row's height comes from its density, not from its text.
const ROW_LINE_HEIGHT: f32 = 16.0;

#[derive(Clone, Copy)]
struct RowPos {
    component: usize,
    index: usize,
}

/// What every row of one list needs besides the item itself.
pub(super) struct Rows<'a, 'b> {
    pub ctx: &'a BodyCtx<'b>,
    pub reorderable: bool,
    pub color_style: ColorStyle,
}

/// How an item's color is drawn: a stripe at the row's start, a tint behind it, or both.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowLook {
    pub stripe: Option<Rgba>,
    pub tint: Option<Rgba>,
}

pub fn row_look(style: ColorStyle, color: Option<Rgba>) -> RowLook {
    let (stripe, tint) = match style {
        ColorStyle::Bar => (color, None),
        ColorStyle::Both => (color, color),
        ColorStyle::Fill => (None, color),
    };
    RowLook { stripe, tint }
}

pub fn items_view(ix: usize, spec: &ItemsSpec, ctx: &BodyCtx) -> AnyElement {
    let env = Rows {
        ctx,
        reorderable: spec.reorderable,
        color_style: spec.color_style,
    };
    let rows = spec.items.iter().enumerate().map(|(index, item)| {
        let pos = RowPos {
            component: ix,
            index,
        };
        item_row(item, pos, &env)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(theme::LIST_GAP))
        .children(rows)
        .into_any_element()
}

/// Row fill, hover fill and ring for an item with the given palette color.
fn row_colors(item: &Item, accent: Option<Rgba>) -> (Rgba, Rgba, Rgba) {
    let ring = if item.selected {
        theme::accent_ring()
    } else {
        gpui::transparent_black().into()
    };
    match (item.selected, accent) {
        (true, Some(c)) => (
            theme::tint(c, theme::ITEM_TINT_SELECTED),
            theme::tint(c, theme::ITEM_TINT_SELECTED),
            ring,
        ),
        (true, None) => (theme::accent_fill(), theme::accent_fill(), ring),
        (false, Some(c)) => (
            theme::tint(c, theme::ITEM_TINT),
            theme::tint(c, theme::ITEM_TINT_HOVER),
            ring,
        ),
        (false, None) => (theme::list_row(), theme::hover(), ring),
    }
}

fn item_row(item: &Item, pos: RowPos, rows: &Rows) -> AnyElement {
    let ctx = rows.ctx;
    let accent = item.color.as_deref().and_then(theme::palette_color);
    let look = row_look(rows.color_style, accent);
    let (fill, hover, ring) = row_colors(item, look.tint);
    let hint = ctx.drop_hint.filter(|hint| hint.target == item.id);
    let onto = hint.is_some_and(|h| h.position == DropPosition::Onto);
    let lines = match item.subtitle {
        Some(_) => RowLines::Two,
        None => RowLines::One,
    };
    let mut row = div()
        .id((
            SharedString::from(format!("{}/{}", ctx.scope, pos.component)),
            pos.index,
        ))
        .relative()
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .pl(px(theme::ITEM_PAD_X + theme::ACCENT_BAR_WIDTH))
        .pr(px(theme::ITEM_PAD_X))
        .min_h(px(ctx.density.row_height(lines)))
        .rounded(px(theme::RADIUS_CONTROL))
        .border_1()
        .border_color(if onto { theme::accent() } else { ring })
        .bg(fill)
        .hover(move |style| style.bg(hover))
        .cursor_pointer();
    if let Some(color) = look.stripe {
        row = row.child(accent_bar(color));
    }
    if let Some(checkbox) = &item.checkbox {
        row = row.child(checkbox_box(checkbox, item, pos, ctx));
    }
    let mut row = row.child(content(item)).child(trailing(item));
    if let Some(hint) = hint {
        row = row.children(drop_line(hint.position));
    }
    row = with_click(row, item, ctx);
    row = with_menu(row, item, pos, ctx);
    row = with_drag(row, item, rows);
    row.into_any_element()
}

/// The box at the row's start. Its click toggles the item and goes no further: the row neither
/// reports a click nor starts a drag.
fn checkbox_box(checkbox: &Checkbox, item: &Item, pos: RowPos, ctx: &BodyCtx) -> impl IntoElement {
    let color = checkbox.color.as_deref().and_then(theme::palette_color);
    let color = color.unwrap_or_else(theme::muted);
    let (id, send, focus) = (item.id.clone(), ctx.sender(), ctx.focus.clone());
    let boxed = div()
        .id((
            SharedString::from(format!("{}/{}/check", ctx.scope, pos.component)),
            pos.index,
        ))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .size(px(theme::CHECKBOX_SIZE))
        .rounded(px(theme::RADIUS_BADGE))
        .border_1()
        .border_color(color)
        .text_size(px(theme::META_TEXT_SIZE))
        .text_color(theme::background())
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            if let Some(focus) = focus.as_ref().filter(|f| !f.contains_focused(window, cx)) {
                window.focus(focus, cx);
            }
            cx.stop_propagation();
        })
        .on_click(move |_, _, cx| send(Event::ItemToggled(id.clone()), cx));
    match checkbox.checked {
        true => boxed.bg(color).child(theme::CHECK_GLYPH),
        false => boxed,
    }
}

fn accent_bar(color: Rgba) -> impl IntoElement {
    div()
        .absolute()
        .left(px(theme::ITEM_PAD_X - 4.0))
        .top(px(7.0))
        .bottom(px(7.0))
        .w(px(theme::ACCENT_BAR_WIDTH))
        .rounded(px(theme::RADIUS_BAR))
        .bg(color)
}

fn drop_line(position: DropPosition) -> Option<impl IntoElement> {
    let line = div()
        .absolute()
        .left_0()
        .right_0()
        .h(px(2.0))
        .rounded(px(theme::RADIUS_BAR))
        .bg(theme::drop_line());
    match position {
        DropPosition::Before => Some(line.top(px(-4.0))),
        DropPosition::After => Some(line.bottom(px(-4.0))),
        DropPosition::Onto => None,
    }
}

fn content(item: &Item) -> impl IntoElement {
    let title = div().flex().items_center().gap_1().child(
        div()
            .truncate()
            .font_weight(theme::WEIGHT_BOLD)
            .child(item.title.clone()),
    );
    let title = if item.pinned {
        title.child(
            div()
                .flex_shrink_0()
                .text_size(px(theme::META_TEXT_SIZE))
                .text_color(theme::accent())
                .child(theme::PIN_GLYPH),
        )
    } else {
        title
    };
    div()
        .flex_1()
        .min_w(px(0.0))
        .flex()
        .flex_col()
        .line_height(px(ROW_LINE_HEIGHT))
        .child(title)
        .children(item.subtitle.clone().map(|subtitle| {
            div()
                .truncate()
                .text_size(px(theme::SUBTITLE_TEXT_SIZE))
                .text_color(theme::muted())
                .child(subtitle)
        }))
}

fn trailing(item: &Item) -> impl IntoElement {
    div()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_end()
        .gap_1()
        .children(item.meta.clone().map(|meta| {
            div()
                .text_size(px(theme::META_TEXT_SIZE))
                .text_color(theme::faint())
                .child(meta)
        }))
        .children(item.badge.clone().map(badge))
}

fn badge(text: String) -> impl IntoElement {
    div()
        .px(px(8.0))
        .py(px(1.0))
        .rounded(px(theme::RADIUS_BADGE))
        .bg(theme::chip())
        .text_size(px(theme::META_TEXT_SIZE))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(theme::text())
        .child(text)
}

pub(super) type Row = gpui::Stateful<gpui::Div>;

/// A url opens in the browser and sends nothing; any other click reports the item.
fn with_click(row: Row, item: &Item, ctx: &BodyCtx) -> Row {
    let url = item.url.clone();
    let id = item.id.clone();
    let send = ctx.sender();
    row.on_click(move |_, _, cx| match &url {
        Some(url) => open_link(url, cx),
        None => send(Event::ItemClicked(id.clone()), cx),
    })
}

fn with_menu(row: Row, item: &Item, pos: RowPos, ctx: &BodyCtx) -> Row {
    if item.menu.is_empty() {
        return row;
    }
    let ui = ctx.ui.clone();
    row.on_mouse_down(MouseButton::Right, move |event: &MouseDownEvent, _, cx| {
        let request = MenuRequest {
            component: pos.component,
            item: pos.index,
            position: event.position,
        };
        ui.open_menu(request, cx);
    })
}
