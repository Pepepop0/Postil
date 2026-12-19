//! Root view state: cards, grid, pointer drags and worker updates.

use std::path::PathBuf;

use gpui::{App, Context, MouseMoveEvent, Pixels, Point, SharedString, Window};
use postil_host::Update;

use super::card::CardState;
use super::menu::OpenMenu;
use super::startup::{self, Startup};
use super::{focus, inputs, widgets};
use crate::grid::{Drag, DragKind, Grid, Metrics, Rect, save_layout};
use crate::paths::Paths;
use crate::render::DropHint;
use crate::theme;

pub struct ActiveDrag {
    pub drag: Drag,
    origin: Point<Pixels>,
    /// The snapped rect the card would take if dropped now (ignoring collisions).
    /// Pointer moves that keep it the same do not re-render anything.
    pub proposal: Option<Rect>,
}

pub struct Hub {
    pub cards: Vec<CardState>,
    pub grid: Grid,
    pub metrics: Metrics,
    pub active_drag: Option<ActiveDrag>,
    pub notices: Vec<String>,
    /// Looked up once: asking the text system for every installed family on each frame is slow.
    pub font: SharedString,
    pub menu: Option<OpenMenu>,
    /// The card and drop position hinted by the row being dragged.
    pub drop_hint: Option<(String, DropHint)>,
    layout_file: Option<PathBuf>,
}

pub struct DragStart<'a> {
    pub id: &'a str,
    pub kind: DragKind,
    pub origin: Point<Pixels>,
}

impl Hub {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let boot = match Paths::resolve() {
            Ok(paths) => startup::start(paths),
            Err(message) => Startup::failed(message),
        };
        Self::with_startup(boot, window, cx)
    }

    pub fn open(paths: Paths, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::with_startup(startup::start(paths), window, cx)
    }

    fn with_startup(boot: Startup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        for notice in &boot.notices {
            eprintln!("postil: {notice}");
        }
        let mut hub = Hub {
            cards: boot.cards,
            grid: boot.grid,
            metrics: Metrics::for_width(0.0, theme::ROW_HEIGHT, theme::GRID_GAP),
            active_drag: None,
            notices: boot.notices,
            font: theme::font_family(cx),
            menu: None,
            drop_hint: None,
            layout_file: boot.paths.map(|p| p.layout_file()),
        };
        for card in &mut hub.cards {
            card.focus = Some(cx.focus_handle());
        }
        // The channel closes by itself when the last extension thread ends.
        let inbox = boot.updates;
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(update) = inbox.recv().await {
                let applied = this.update_in(cx, |hub, window, cx| hub.apply(update, window, cx));
                if applied.is_err() {
                    break;
                }
            }
        })
        .detach();
        let this = cx.weak_entity();
        // Best effort: the process may exit before a worker handles what is sent here.
        window.on_window_should_close(cx, move |_, cx| {
            // An Err means the hub is already gone.
            let _ = this.update(cx, |hub, cx| hub.flush_documents(cx));
            true
        });
        hub
    }

    pub fn add_card(&mut self, mut card: CardState, cx: &mut Context<Self>) {
        card.focus = Some(cx.focus_handle());
        self.grid.place(&card.id);
        self.cards.push(card);
    }

    pub fn apply(&mut self, update: Update, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.cards.iter_mut().find(|c| c.id == update.extension) else {
            return;
        };
        let had_focus = focus::holds_focus(card, window, cx);
        let id = card.id.clone();
        let fresh_notice = card.record(update);
        widgets::sync(card, window, cx);
        inputs::sync(card, window, cx);
        focus::restore_after_update(card, had_focus, window, cx);
        if let Some(serial) = fresh_notice {
            self.expire_notice_later(id, serial, cx);
        }
        cx.notify();
    }

    fn flush_documents(&self, cx: &mut App) {
        for card in &self.cards {
            widgets::flush_documents(card, cx);
        }
    }

    pub fn begin_drag(&mut self, start: DragStart, cx: &mut Context<Self>) {
        self.active_drag = Some(ActiveDrag {
            drag: Drag {
                id: start.id.to_string(),
                kind: start.kind,
                dx: 0.0,
                dy: 0.0,
            },
            origin: start.origin,
            proposal: self.grid.rect(start.id),
        });
        cx.notify();
    }

    pub fn drag_to(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(active) = self.active_drag.as_mut() else {
            return;
        };
        if !event.dragging() {
            self.end_drag(cx);
            return;
        }
        active.drag.dx = f32::from(event.position.x - active.origin.x);
        active.drag.dy = f32::from(event.position.y - active.origin.y);
        let proposal = self.grid.propose(&active.drag, &self.metrics);
        if proposal == active.proposal {
            return;
        }
        active.proposal = proposal;
        cx.notify();
    }

    pub fn end_drag(&mut self, cx: &mut Context<Self>) {
        let Some(active) = self.active_drag.take() else {
            return;
        };
        let before = self.grid.rect(&active.drag.id);
        let moved = self.grid.apply_drag(&active.drag, &self.metrics);
        if moved.is_ok_and(|rect| Some(rect) != before) {
            self.persist_layout();
        }
        cx.notify();
    }

    /// Where the card's content is laid out. A card being resized keeps its committed size
    /// (re-wrapping its content on every pointer move is what makes resizing slow); a card
    /// being moved follows its snapped proposal.
    pub fn display_rect(&self, id: &str) -> Option<Rect> {
        match &self.active_drag {
            Some(active) if active.drag.id == id && active.drag.kind == DragKind::Move => {
                active.proposal
            }
            _ => self.grid.rect(id),
        }
    }

    /// The outline of the size a resize would give, drawn instead of resizing the card live.
    pub fn resize_ghost(&self) -> Option<Rect> {
        let active = self.active_drag.as_ref()?;
        (active.drag.kind == DragKind::Resize)
            .then_some(active.proposal)
            .flatten()
    }

    /// True while the card is being moved by its title bar.
    pub fn moving(&self, id: &str) -> bool {
        self.active_drag
            .as_ref()
            .is_some_and(|a| a.drag.id == id && a.drag.kind == DragKind::Move)
    }

    fn persist_layout(&mut self) {
        let Some(path) = &self.layout_file else {
            return;
        };
        let Err(message) = save_layout(path, &self.grid.to_layout()) else {
            return;
        };
        eprintln!("postil: {message}");
        if !self.notices.contains(&message) {
            self.notices.push(message);
        }
    }
}
