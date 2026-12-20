//! Root view state: cards, grid, pointer drags and worker updates.

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    App, AppContext, Context, Entity, FocusHandle, MouseMoveEvent, Pixels, Point, SharedString,
    Window,
};
use postil_host::{Ports, SizeClass, Update};

use super::card::CardState;
use super::menu::OpenMenu;
use super::palette::OpenPaletteDialog;
use super::registry::Registry;
use super::settings_dialog::OpenSettingsDialog;
use super::startup::{self, Startup};
use super::{focus, inputs, widgets};
use crate::chrome::{SystemWindow, Topbar, WindowActions};
use crate::grid::{Drag, DragKind, Grid, Metrics, Rect, save_layout};
use crate::paths::Paths;
use crate::render::DropHint;
use crate::theme::{self, Density};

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
    /// How tall list rows are; the app preference once settings exist.
    pub density: Density,
    /// The extensions on disk, which are active, and the state files behind them.
    pub registry: Registry,
    /// The open settings dialog, if any.
    pub(super) settings: Option<OpenSettingsDialog>,
    /// The open command palette, if any.
    pub(super) palette: Option<OpenPaletteDialog>,
    /// Holds the focus while nothing else does, so app-wide actions and shortcuts reach the hub.
    pub(super) root_focus: FocusHandle,
    /// Whether the canvas is in organize mode (drag and resize cards); always off at startup.
    pub(super) organize: bool,
    /// The top row; its middle shows the path of the expanded card.
    pub topbar: Entity<Topbar>,
    /// The card filling the canvas, if any.
    pub expanded: Option<String>,
    window_actions: Rc<dyn WindowActions>,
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
            Ok(paths) => startup::start(paths, Ports::production()),
            Err(message) => Startup::failed(message),
        };
        Self::with_startup(boot, window, cx)
    }

    pub fn open(paths: Paths, window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::open_with(paths, Ports::production(), window, cx)
    }

    /// Like [`Hub::open`] with the adapters to the outside world given (fakes in tests).
    pub fn open_with(
        paths: Paths,
        ports: Ports,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::with_startup(startup::start(paths, ports), window, cx)
    }

    fn with_startup(boot: Startup, window: &mut Window, cx: &mut Context<Self>) -> Self {
        for notice in &boot.notices {
            eprintln!("postil: {notice}");
        }
        let window_actions: Rc<dyn WindowActions> = Rc::new(SystemWindow);
        let mut hub = Hub {
            cards: boot.cards,
            grid: boot.grid,
            metrics: Metrics::for_width(0.0, theme::ROW_HEIGHT, theme::GRID_GAP),
            active_drag: None,
            notices: boot.notices,
            font: theme::font_family(cx),
            menu: None,
            drop_hint: None,
            density: boot.registry.prefs.density,
            registry: boot.registry,
            settings: None,
            palette: None,
            root_focus: cx.focus_handle(),
            organize: false,
            topbar: cx.new(|_| Topbar::new(window_actions.clone())),
            expanded: None,
            window_actions,
            layout_file: boot.paths.map(|p| p.layout_file()),
        };
        for card in &mut hub.cards {
            card.focus = Some(cx.focus_handle());
            card.send_size(SizeClass::Compact);
        }
        hub.listen_to_topbar(window, cx);
        window.focus(&hub.root_focus, cx);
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

    /// Replaces what the topbar and the resize edges ask of the platform window.
    pub fn set_window_actions(&mut self, actions: Rc<dyn WindowActions>, cx: &mut Context<Self>) {
        self.window_actions = actions.clone();
        self.topbar
            .update(cx, |topbar, cx| topbar.set_actions(actions, cx));
        cx.notify();
    }

    pub fn set_density(&mut self, density: Density, cx: &mut Context<Self>) {
        self.density = density;
        self.registry.prefs.density = density;
        self.persist_prefs();
        cx.notify();
    }

    pub fn window_actions(&self) -> &Rc<dyn WindowActions> {
        &self.window_actions
    }

    pub fn add_card(&mut self, mut card: CardState, cx: &mut Context<Self>) {
        card.focus = Some(cx.focus_handle());
        card.send_size(SizeClass::Compact);
        self.grid.place(&card.id);
        self.cards.push(card);
    }

    pub fn apply(&mut self, update: Update, window: &mut Window, cx: &mut Context<Self>) {
        self.registry.note_update(&update);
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
        self.refresh_chrome(cx);
        cx.notify();
    }

    pub(super) fn flush_documents(&self, cx: &mut App) {
        for card in &self.cards {
            widgets::flush_documents(card, cx);
        }
    }

    /// Starts moving or resizing a card; only organize mode does that.
    pub fn begin_drag(&mut self, start: DragStart, cx: &mut Context<Self>) {
        if !self.organize {
            return;
        }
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

    /// Where the card's content is laid out. A card being resized already takes the snapped
    /// size; a card being moved keeps its slot (it is drawn following the pointer instead).
    pub fn display_rect(&self, id: &str) -> Option<Rect> {
        match &self.active_drag {
            Some(active) if active.drag.id == id && active.drag.kind == DragKind::Resize => {
                active.proposal
            }
            _ => self.grid.rect(id),
        }
    }

    /// True while the card is being moved by its title bar.
    pub fn moving(&self, id: &str) -> bool {
        self.active_drag
            .as_ref()
            .is_some_and(|a| a.drag.id == id && a.drag.kind == DragKind::Move)
    }

    pub(super) fn persist_layout(&mut self) {
        let Some(path) = &self.layout_file else {
            return;
        };
        let mut layout = self.grid.to_layout();
        layout.card.extend(self.registry.hidden.iter().cloned());
        let Err(message) = save_layout(path, &layout) else {
            return;
        };
        self.report(message);
    }

    /// Shows a problem on the canvas (and on stderr) once.
    pub(super) fn report(&mut self, message: String) {
        eprintln!("postil: {message}");
        if !self.notices.contains(&message) {
            self.notices.push(message);
        }
    }
}
