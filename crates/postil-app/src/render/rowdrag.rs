//! Dragging list rows: the payload, its ghost and the drop handlers of reorderable lists.

use gpui::{
    AppContext, Context, DragMoveEvent, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};
use postil_host::{Drop, DropPosition, Event, Item};

use super::items::{Row, Rows};
use super::sink::DropHint;
use crate::theme;

/// What a dragged row carries; rows and chips of the same card accept it.
#[derive(Clone)]
pub struct RowDrag {
    pub card: String,
    pub item: String,
    title: SharedString,
}

struct DragGhost(SharedString);

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(theme::ITEM_PAD_X))
            .py(px(6.0))
            .rounded(px(theme::RADIUS_CONTROL))
            .bg(theme::menu_background())
            .border_1()
            .border_color(theme::accent_ring())
            .text_size(px(theme::TEXT_SIZE))
            .text_color(theme::text())
            .child(self.0.clone())
    }
}

pub(super) fn with_drag(row: Row, item: &Item, rows: &Rows) -> Row {
    let (ctx, reorderable) = (rows.ctx, rows.reorderable);
    if !ctx.draggable {
        return row;
    }
    let payload = RowDrag {
        card: ctx.scope.to_string(),
        item: item.id.clone(),
        title: item.title.clone().into(),
    };
    let row = row.on_drag(payload, |drag, _, _, cx| {
        cx.new(|_| DragGhost(drag.title.clone()))
    });
    if !reorderable {
        return row;
    }
    let (card, id, ui, send) = (
        ctx.scope.to_string(),
        item.id.clone(),
        ctx.ui.clone(),
        ctx.sender(),
    );
    let (move_card, move_id, move_ui) = (card.clone(), id.clone(), ui.clone());
    row.on_drag_move(move |event: &DragMoveEvent<RowDrag>, _, cx| {
        let drag = event.drag(cx);
        let hovering = event.bounds.contains(&event.event.position);
        if !hovering || drag.card != move_card || drag.item == move_id {
            return;
        }
        let position = position_in(event);
        move_ui.set_drop_hint(
            DropHint {
                target: move_id.clone(),
                position,
            },
            cx,
        );
    })
    .on_drop(move |drag: &RowDrag, _, cx| {
        if drag.card != card || drag.item == id {
            return;
        }
        let position = ui.take_drop_hint(&id, cx).unwrap_or(DropPosition::After);
        let dropped = Drop {
            item: drag.item.clone(),
            target: id.clone(),
            position,
        };
        send(Event::Dropped(dropped), cx);
    })
}

/// Top quarter of the row: before it; bottom quarter: after it; the middle: onto it.
fn position_in(event: &DragMoveEvent<RowDrag>) -> DropPosition {
    let height = f32::from(event.bounds.size.height).max(1.0);
    let fraction = f32::from(event.event.position.y - event.bounds.origin.y) / height;
    match fraction {
        f if f < 0.25 => DropPosition::Before,
        f if f > 0.75 => DropPosition::After,
        _ => DropPosition::Onto,
    }
}
