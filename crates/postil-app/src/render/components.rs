//! Turns a card's components into GPUI elements and wires their events to the worker.

use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use postil_host::{Button, Command, Component, Event, Field, FormSpec, Item, MarkdownDoc, Metric};

use super::button::button;
use super::editor::TextEditor;
use super::label::section_label;
use super::link::open_link;
use super::markdown_view::markdown_view;
use super::sink::CommandSink;
use crate::theme;

#[derive(Default)]
pub struct Widgets {
    /// Editable markdown, by component index: their edits are reported to the extension.
    pub documents: HashMap<usize, Entity<TextEditor>>,
    /// Form inputs, by (component index, field index): read only when the form is submitted.
    pub fields: HashMap<(usize, usize), Entity<TextEditor>>,
}

pub struct BodyCtx<'a> {
    /// Unique per card; prefix of every element id.
    pub scope: &'a str,
    /// `None` for cards without a running extension.
    pub sink: Option<Rc<dyn CommandSink>>,
    pub widgets: &'a Widgets,
}

impl BodyCtx<'_> {
    fn sender(&self) -> impl Fn(Event) + 'static {
        let sink = self.sink.clone();
        move |event| {
            if let Some(sink) = &sink {
                sink.send(Command::Event(event));
            }
        }
    }

    fn scoped(&self, component: usize) -> SharedString {
        format!("{}/{component}", self.scope).into()
    }
}

pub fn render_components(components: &[Component], ctx: &BodyCtx) -> Vec<AnyElement> {
    components
        .iter()
        .enumerate()
        .map(|(ix, component)| match component {
            Component::Text(text) => text_view(text),
            Component::Markdown(doc) => markdown_component(ix, doc, ctx),
            Component::Metric(metric) => metric_view(metric),
            Component::Items(items) => items_view(ix, items, ctx),
            Component::Form(form) => form_view(ix, form, ctx),
        })
        .collect()
}

pub fn render_buttons(buttons: &[Button], ctx: &BodyCtx) -> Option<AnyElement> {
    if buttons.is_empty() {
        return None;
    }
    let row = div().flex().flex_row().flex_wrap().gap(px(theme::LIST_GAP));
    let send = Rc::new(ctx.sender());
    let row = row.children(buttons.iter().enumerate().map(|(ix, b)| {
        let (send, id) = (send.clone(), b.id.clone());
        button(("action", ix), b.label.clone(), move |_, _, _| {
            send(Event::Action(id.clone()))
        })
    }));
    Some(row.into_any_element())
}

fn text_view(text: &str) -> AnyElement {
    div().child(text.to_string()).into_any_element()
}

fn metric_view(metric: &Metric) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .child(section_label(&metric.label))
        .child(
            div()
                .text_size(px(theme::METRIC_TEXT_SIZE))
                .font_weight(theme::WEIGHT_EXTRA_BOLD)
                .child(metric.value.clone()),
        )
        .into_any_element()
}

fn markdown_component(ix: usize, doc: &MarkdownDoc, ctx: &BodyCtx) -> AnyElement {
    if !doc.editable {
        return markdown_view(&doc.source, &ctx.scoped(ix));
    }
    let Some(editor) = ctx.widgets.documents.get(&ix) else {
        return text_view(&doc.source);
    };
    div()
        .flex_1()
        .min_h(px(120.0))
        .child(editor.clone())
        .into_any_element()
}

fn items_view(ix: usize, items: &[Item], ctx: &BodyCtx) -> AnyElement {
    let scope = ctx.scoped(ix);
    div()
        .flex()
        .flex_col()
        .gap(px(theme::LIST_GAP))
        .children(
            items
                .iter()
                .enumerate()
                .map(|(i, item)| item_row(item, (scope.clone(), i), ctx)),
        )
        .into_any_element()
}

fn item_row(item: &Item, id: (SharedString, usize), ctx: &BodyCtx) -> AnyElement {
    let text = div()
        .flex_1()
        .flex()
        .flex_col()
        .child(
            div()
                .font_weight(theme::WEIGHT_BOLD)
                .child(item.title.clone()),
        )
        .children(item.subtitle.clone().map(|subtitle| {
            div()
                .text_size(px(theme::SUBTITLE_TEXT_SIZE))
                .text_color(theme::muted())
                .child(subtitle)
        }));
    let row = div()
        .id(id)
        .flex()
        .flex_row()
        .items_center()
        .gap_2()
        .px(px(theme::ITEM_PAD_X))
        .py(px(theme::ITEM_PAD_Y))
        .rounded(px(theme::RADIUS_CARD))
        .bg(theme::list_row())
        .child(text)
        .children(item.badge.clone().map(badge));
    if item.url.is_none() && item.action.is_none() {
        return row.into_any_element();
    }
    let url = item.url.clone();
    let action = item.action.clone();
    let send = ctx.sender();
    row.cursor_pointer()
        .hover(|style| style.bg(theme::hover()))
        .on_click(move |_, _, cx| {
            if let Some(url) = &url {
                open_link(url, cx);
            }
            if let Some(action) = &action {
                send(Event::Action(action.clone()));
            }
        })
        .into_any_element()
}

fn badge(text: String) -> impl IntoElement {
    div()
        .px(px(8.0))
        .py(px(1.0))
        .rounded(px(theme::RADIUS_CHIP))
        .bg(theme::chip())
        .text_size(px(theme::META_TEXT_SIZE))
        .font_weight(theme::WEIGHT_SEMIBOLD)
        .text_color(theme::text())
        .child(text)
}

fn form_view(ix: usize, form: &FormSpec, ctx: &BodyCtx) -> AnyElement {
    let inputs: Vec<(String, Entity<TextEditor>)> = form
        .fields
        .iter()
        .enumerate()
        .filter_map(|(f, name)| Some((name.clone(), ctx.widgets.fields.get(&(ix, f))?.clone())))
        .collect();
    let rows: Vec<_> = inputs
        .iter()
        .map(|(name, editor)| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(section_label(name))
                .child(
                    div()
                        .h(px(theme::TEXT_SIZE * 2.4))
                        .rounded(px(theme::RADIUS_CONTROL))
                        .bg(theme::input_background())
                        .child(editor.clone()),
                )
        })
        .collect();
    let send = ctx.sender();
    let submit = button(
        ("submit", ix),
        form.submit_label.clone(),
        move |_, _, cx| {
            let fields: Vec<Field> = inputs
                .iter()
                .map(|(name, editor)| Field {
                    name: name.clone(),
                    value: editor.read(cx).text().to_string(),
                })
                .collect();
            send(Event::Submitted(fields));
        },
    );
    div()
        .flex()
        .flex_col()
        .gap_2()
        .children(rows)
        .child(div().flex().child(submit))
        .into_any_element()
}
