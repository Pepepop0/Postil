//! Root view state: cards, grid, pointer drags and worker updates.

use std::path::PathBuf;

use async_channel::Receiver;
use gpui::{Context, MouseMoveEvent, Pixels, Point, Window};
use postil_host::Update;

use super::card::CardState;
use super::startup::{self, Startup};
use super::widgets;
use crate::grid::{Drag, DragKind, Grid, Metrics, Rect, save_layout};
use crate::paths::Paths;
use crate::theme;

pub struct ActiveDrag {
    pub drag: Drag,
    origin: Point<Pixels>,
}

pub struct Hub {
    pub cards: Vec<CardState>,
    pub grid: Grid,
    pub metrics: Metrics,
    pub active_drag: Option<ActiveDrag>,
    pub notices: Vec<String>,
    layout_file: Option<PathBuf>,
}

impl Hub {
    /// Opens the hub on the paths of the current environment.
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        match Paths::resolve() {
            Ok(paths) => Self::open(paths, window, cx),
            Err(message) => {
                eprintln!("postil: {message}");
                let (_, inbox) = async_channel::unbounded();
                Self::with_startup(
                    Startup {
                        paths: None,
                        cards: Vec::new(),
                        grid: Grid::default(),
                        notices: vec![message],
                    },
                    inbox,
                    window,
                    cx,
                )
            }
        }
    }

    /// Loads the extensions under `paths` and starts their workers.
    pub fn open(paths: Paths, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (updates, inbox) = async_channel::unbounded();
        let boot = startup::start(paths, updates);
        Self::with_startup(boot, inbox, window, cx)
    }

    fn with_startup(
        boot: Startup,
        inbox: Receiver<Update>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hub = Hub {
            cards: boot.cards,
            grid: boot.grid,
            metrics: Metrics::for_width(0.0, theme::ROW_HEIGHT, theme::GRID_GAP),
            active_drag: None,
            notices: boot.notices,
            layout_file: boot.paths.map(|p| p.layout_file()),
        };
        // The channel closes by itself when the last extension thread ends.
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(update) = inbox.recv().await {
                let applied = this.update_in(cx, |hub, window, cx| hub.apply(update, window, cx));
                if applied.is_err() {
                    break;
                }
            }
        })
        .detach();
        hub
    }

    fn apply(&mut self, update: Update, window: &mut Window, cx: &mut Context<Self>) {
        let Some(card) = self.cards.iter_mut().find(|c| c.id == update.extension) else {
            return;
        };
        card.record(update);
        widgets::sync(card, window, cx);
        cx.notify();
    }

    pub fn begin_drag(
        &mut self,
        (id, kind): (&str, DragKind),
        origin: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.active_drag = Some(ActiveDrag {
            drag: Drag {
                id: id.to_string(),
                kind,
                dx: 0.0,
                dy: 0.0,
            },
            origin,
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
        cx.notify();
    }

    /// Drops the card on the snapped cell, or back where it was on collision; saves the layout.
    pub fn end_drag(&mut self, cx: &mut Context<Self>) {
        let Some(active) = self.active_drag.take() else {
            return;
        };
        if self.grid.apply_drag(&active.drag, &self.metrics).is_ok() {
            self.persist_layout();
        }
        cx.notify();
    }

    /// Where the card is drawn: the live snapped position while it is being dragged.
    pub fn display_rect(&self, id: &str) -> Option<Rect> {
        match &self.active_drag {
            Some(active) if active.drag.id == id => self.grid.propose(&active.drag, &self.metrics),
            _ => self.grid.rect(id),
        }
    }

    pub fn dragging(&self, id: &str) -> bool {
        self.active_drag.as_ref().is_some_and(|a| a.drag.id == id)
    }

    fn persist_layout(&mut self) {
        let Some(path) = &self.layout_file else {
            return;
        };
        if let Err(message) = save_layout(path, &self.grid.to_layout()) {
            eprintln!("postil: {message}");
            self.notices.push(message);
        }
    }
}
