//! The palette content: the query field, the filtered entries and the key hints.

use gpui::prelude::FluentBuilder;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, EventEmitter, Focusable, FontWeight,
    HighlightStyle, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, StyledText, Window, div, px,
};

use super::filter::{Match, rank};
use crate::icons::{Icon, icon};
use crate::theme;
use crate::widgets::{Step, TextField, TextFieldEvent, key_cap, scrollbar, step, step_for_key};

const ROW_HEIGHT: f32 = 38.0;
const HEADER_HEIGHT: f32 = 56.0;
const PLACEHOLDER: &str = "Pesquisar e executar";
const EMPTY_TEXT: &str = "Nada encontrado";

/// What choosing an entry does; the hub carries it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteCommand {
    OpenSettings,
    SetOrganize(bool),
    SetExtension { id: String, active: bool },
    GoToCard(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaletteItem {
    pub label: String,
    /// Shown dimmed at the right end of the row.
    pub detail: Option<String>,
    pub command: PaletteCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaletteEvent {
    Run(PaletteCommand),
    Close,
}

pub struct PaletteView {
    items: Vec<PaletteItem>,
    matches: Vec<Match>,
    selected: usize,
    field: Entity<TextField>,
    scroll: ScrollHandle,
}

impl EventEmitter<PaletteEvent> for PaletteView {}

impl PaletteView {
    pub fn new(items: Vec<PaletteItem>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::new("", window, cx).with_placeholder(PLACEHOLDER));
        cx.subscribe(&field, |view, _, event: &TextFieldEvent, cx| match event {
            TextFieldEvent::Changed(query) => view.set_query(query, cx),
            TextFieldEvent::Submitted(_) => view.run_selected(cx),
            TextFieldEvent::Cancelled => cx.emit(PaletteEvent::Close),
            TextFieldEvent::Blurred(_) => {}
        })
        .detach();
        let mut view = Self {
            items,
            matches: Vec::new(),
            selected: 0,
            field,
            scroll: ScrollHandle::new(),
        };
        view.set_query("", cx);
        view
    }

    /// Gives the query field the keyboard focus.
    pub fn focus_field(&self, window: &mut Window, cx: &mut App) {
        let focus = self.field.focus_handle(cx);
        window.focus(&focus, cx);
    }

    pub fn query_field(&self) -> &Entity<TextField> {
        &self.field
    }

    /// The labels that pass the filter, in the order shown.
    pub fn labels(&self) -> Vec<&str> {
        let shown = self.matches.iter();
        shown.map(|m| self.items[m.index].label.as_str()).collect()
    }

    pub fn selected_label(&self) -> Option<&str> {
        let found = self.matches.get(self.selected)?;
        Some(self.items[found.index].label.as_str())
    }

    fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        let labels: Vec<&str> = self.items.iter().map(|i| i.label.as_str()).collect();
        self.matches = rank(query, &labels);
        self.selected = 0;
        self.scroll.scroll_to_item(0);
        cx.notify();
    }

    fn move_selection(&mut self, movement: Step, cx: &mut Context<Self>) {
        self.selected = step(self.selected, self.matches.len(), movement);
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    fn run_selected(&mut self, cx: &mut Context<Self>) {
        self.run(self.selected, cx);
    }

    fn run(&mut self, position: usize, cx: &mut Context<Self>) {
        let Some(found) = self.matches.get(position) else {
            return;
        };
        let command = self.items[found.index].command.clone();
        cx.emit(PaletteEvent::Run(command));
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let movement = match event.keystroke.key.as_str() {
            key @ ("up" | "down") => step_for_key(key),
            _ => None,
        };
        let Some(movement) = movement else {
            return;
        };
        self.move_selection(movement, cx);
        cx.stop_propagation();
    }

    fn row(&self, position: usize, found: &Match, cx: &mut Context<Self>) -> AnyElement {
        let item = &self.items[found.index];
        let selected = position == self.selected;
        div()
            .id(("palette-row", position))
            .h(px(ROW_HEIGHT))
            .flex_shrink_0()
            .mx(px(theme::SPACE_8))
            .px(px(theme::SPACE_12))
            .flex()
            .items_center()
            .gap(px(theme::SPACE_12))
            .rounded(px(9.0))
            .text_size(px(13.5))
            .text_color(theme::text_1())
            .cursor_pointer()
            .when(selected, |row| row.bg(theme::state_selected()))
            .on_click(cx.listener(move |view, _, _, cx| view.run(position, cx)))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(highlighted(&item.label, found)),
            )
            .children(item.detail.clone().map(|detail| {
                div()
                    .text_size(px(theme::SMALL_TEXT_SIZE))
                    .text_color(theme::text_3())
                    .child(detail)
            }))
            .into_any_element()
    }

    fn header(&self) -> impl IntoElement {
        div()
            .h(px(HEADER_HEIGHT))
            .flex_shrink_0()
            .px(px(theme::SPACE_20))
            .flex()
            .items_center()
            .gap(px(theme::SPACE_12))
            .border_b_1()
            .border_color(theme::border())
            .child(icon(Icon::Search, 18.0).text_color(theme::text_2()))
            .child(div().flex_1().child(self.field.clone()))
            .child(key_cap("Esc"))
    }

    fn footer() -> impl IntoElement {
        let hint = |key: &'static str, text: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(theme::SPACE_6))
                .child(key_cap(key))
                .child(text)
        };
        div()
            .h(px(40.0))
            .flex_shrink_0()
            .px(px(theme::SPACE_16))
            .flex()
            .items_center()
            .gap(px(theme::SPACE_20))
            .border_t_1()
            .border_color(theme::border())
            .text_size(px(11.5))
            .text_color(theme::text_3())
            .child(hint("↑↓", "navegar"))
            .child(hint("↵", "executar"))
            .child(hint("Esc", "fechar"))
    }
}

/// The label with the part the query matched in the accent color.
fn highlighted(label: &str, found: &Match) -> StyledText {
    let style = HighlightStyle {
        color: Some(theme::accent().into()),
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    let runs = match found.range.is_empty() {
        true => Vec::new(),
        false => vec![(found.range.clone(), style)],
    };
    StyledText::new(SharedString::from(label.to_owned())).with_highlights(runs)
}

impl Render for PaletteView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut rows = Vec::new();
        for (position, found) in self.matches.iter().enumerate() {
            rows.push(self.row(position, found, cx));
        }
        let empty = rows.is_empty().then(|| {
            div()
                .p(px(theme::SPACE_20))
                .text_size(px(theme::TEXT_SIZE))
                .text_color(theme::text_3())
                .child(EMPTY_TEXT)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::bg_popover())
            .on_key_down(cx.listener(|view, event, _, cx| view.on_key(event, cx)))
            .child(self.header())
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.0))
                    .child(
                        div()
                            .id("palette-list")
                            .size_full()
                            .py(px(theme::SPACE_8))
                            .flex()
                            .flex_col()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(rows)
                            .children(empty),
                    )
                    .child(scrollbar("palette-scroll", &self.scroll)),
            )
            .child(Self::footer())
    }
}
