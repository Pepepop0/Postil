//! Turns a card's components into GPUI elements and wires their events to the worker.

use std::collections::HashMap;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, SharedString, Styled, div, px,
};
use postil_host::{Button, Component, Event, Field, FormSpec, MarkdownDoc, Metric};

use super::bars::bars_view;
use super::button::button;
use super::chips::chip_row;
use super::editor::TextEditor;
use super::images::ImageStore;
use super::input::{InputState, input_view};
use super::items::items_view;
use super::label::section_label;
use super::markdown_view::markdown_view;
use super::sink::{CardUi, DropHint, Outbox};
use crate::theme;

#[derive(Default)]
pub struct Widgets {
    /// Editable markdown, by component index: their edits are reported to the extension.
    pub documents: HashMap<usize, Entity<TextEditor>>,
    /// Form inputs, by (component index, field index): read only when the form is submitted.
    pub fields: HashMap<(usize, usize), Entity<TextEditor>>,
    /// `Input` components, by component index.
    pub inputs: HashMap<usize, InputState>,
    /// Reads images from the extension's files root; filled by `widgets::sync`.
    pub images: Option<ImageStore>,
}

pub struct BodyCtx<'a> {
    /// The card id; unique per card and prefix of every element id.
    pub scope: &'a str,
    /// `None` for cards without a running extension.
    pub outbox: Outbox,
    pub widgets: &'a Widgets,
    pub app: &'a App,
    pub ui: Rc<dyn CardUi>,
    /// Where the row being dragged would land; only set while a drag is active.
    pub drop_hint: Option<&'a DropHint>,
    /// Rows can be picked up: the list is reorderable or some button accepts drops.
    pub draggable: bool,
    /// The card's focus handle; presses that stop propagation focus the card themselves.
    pub focus: Option<gpui::FocusHandle>,
    /// How tall list rows are.
    pub density: theme::Density,
}

impl BodyCtx<'_> {
    /// Sends an event to the card's extension, after any edit still waiting to be reported.
    pub(super) fn sender(&self) -> impl Fn(Event, &mut App) + 'static {
        let outbox = self.outbox.clone();
        move |event, cx| outbox.send(event, cx)
    }

    fn scoped(&self, component: usize) -> SharedString {
        format!("{}/{component}", self.scope).into()
    }

    pub(super) fn scoped_id(&self, kind: &str) -> SharedString {
        format!("{}/{kind}", self.scope).into()
    }
}

pub fn render_components(components: &[Component], ctx: &BodyCtx) -> Vec<AnyElement> {
    render_components_from(components, 0, ctx)
}

/// Renders `components` whose first one sits at index `first` of the card's components.
pub fn render_components_from(
    components: &[Component],
    first: usize,
    ctx: &BodyCtx,
) -> Vec<AnyElement> {
    components
        .iter()
        .enumerate()
        .map(|(ix, component)| (first + ix, component))
        .map(|(ix, component)| match component {
            Component::Text(text) => text_view(text),
            Component::Heading(text) => heading_view(text),
            Component::Input(spec) => input_view(ix, spec, ctx),
            Component::Buttons(buttons) => chip_row(buttons, ctx.scoped(ix), ctx),
            Component::Markdown(doc) => markdown_component(ix, doc, ctx),
            Component::Metric(metric) => metric_view(metric),
            Component::Items(spec) => items_view(ix, spec, ctx),
            Component::Form(form) => form_view(ix, form, ctx),
            Component::Bars(spec) => bars_view(spec),
        })
        .collect()
}

/// The card's own buttons, shown as a toolbar under the title.
pub fn render_toolbar(buttons: &[Button], ctx: &BodyCtx) -> Option<AnyElement> {
    if buttons.is_empty() {
        return None;
    }
    Some(chip_row(buttons, ctx.scoped_id("toolbar"), ctx))
}

fn heading_view(text: &str) -> AnyElement {
    div()
        .pt(px(6.0))
        .child(section_label(text))
        .into_any_element()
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
        let images = doc.images.then_some(ctx.widgets.images.as_ref()).flatten();
        let view = markdown_view(&doc.source, &ctx.scoped(ix), images);
        return with_toggle(view, doc.toggle_action.clone(), ctx);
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

/// A double click on the rendered document sends the toggle action, to go back to editing.
fn with_toggle(view: AnyElement, action: Option<String>, ctx: &BodyCtx) -> AnyElement {
    let Some(action) = action else {
        return view;
    };
    let send = ctx.sender();
    div()
        .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
            if event.click_count == 2 {
                send(Event::Action(action.clone()), cx);
            }
        })
        .child(view)
        .into_any_element()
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
                        .bg(theme::bg_field())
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
            send(Event::Submitted(fields), cx);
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
