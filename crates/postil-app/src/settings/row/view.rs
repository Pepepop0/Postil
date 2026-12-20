//! Drawing a setting row: its text, and the control that fits the kind of setting.

use gpui::{
    AnyElement, Context, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px,
};
use postil_host::{SecretState, SettingKind};

use super::control::{MultiControl, SecretControl};
use super::{Control, SettingRow};
use crate::settings::page::{RowText, outline_button, row};
use crate::theme;

const TEXT_WIDTH: f32 = 260.0;
const SECRET_WIDTH: f32 = 180.0;
const MASK: &str = "••••••••";

impl SettingRow {
    fn control_element(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.control {
            Control::Text(field) => sized(TEXT_WIDTH, field.clone()),
            Control::Secret(control) => self.secret_element(control, cx),
            Control::Toggle(switch) => switch.clone().into_any_element(),
            Control::Select(dropdown) => dropdown.clone().into_any_element(),
            Control::Segmented(segmented) => segmented.clone().into_any_element(),
            Control::Multi(control) => multi_element(control),
            Control::Action => self.action_element(cx),
        }
    }

    fn secret_element(&self, control: &SecretControl, cx: &mut Context<Self>) -> AnyElement {
        let id = |name: &str| SharedString::from(format!("{name}-{}", self.setting.key));
        match (&control.state, control.editing) {
            (SecretState::Unavailable(_), _) => static_field(false),
            (SecretState::Saved, false) => div()
                .flex()
                .items_center()
                .gap(px(theme::SPACE_8))
                .child(static_field(true))
                .child(outline_button(
                    id("replace"),
                    "Substituir",
                    cx.listener(|row, _, window, cx| row.begin_replace(window, cx)),
                ))
                .child(outline_button(
                    id("clear"),
                    "Limpar",
                    cx.listener(|row, _, _, cx| row.clear_secret(cx)),
                ))
                .into_any_element(),
            _ => sized(SECRET_WIDTH, control.field.clone()),
        }
    }

    fn action_element(&self, cx: &mut Context<Self>) -> AnyElement {
        let SettingKind::Action(action) = &self.setting.kind else {
            return div().into_any_element();
        };
        let id = SharedString::from(format!("action-{}", action.id));
        outline_button(
            id,
            action.label.clone(),
            cx.listener(|row, _, _, cx| row.press(cx)),
        )
        .into_any_element()
    }

    /// A secret the keyring refused says why; everything else shows its own error.
    fn problem(&self) -> Option<SharedString> {
        if let Control::Secret(SecretControl {
            state: SecretState::Unavailable(reason),
            ..
        }) = &self.control
        {
            return Some(format!("Cofre indisponível: {reason}").into());
        }
        self.error.clone().map(SharedString::from)
    }
}

fn sized(width: f32, view: impl IntoElement) -> AnyElement {
    div().w(px(width)).child(view).into_any_element()
}

/// A field that cannot be edited: the dots of a saved secret, or a dimmed box.
fn static_field(saved: bool) -> AnyElement {
    div()
        .w(px(SECRET_WIDTH))
        .h(px(theme::CONTROL_HEIGHT))
        .px(px(theme::SPACE_8))
        .flex()
        .items_center()
        .rounded(px(theme::RADIUS_CHIP))
        .border_1()
        .border_color(theme::border())
        .bg(theme::bg_field())
        .text_size(px(theme::SMALL_TEXT_SIZE))
        .text_color(if saved {
            theme::text_2()
        } else {
            theme::text_4()
        })
        .child(MASK)
        .into_any_element()
}

fn multi_element(control: &MultiControl) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(theme::SPACE_12))
        .child(
            div()
                .text_size(px(theme::SMALL_TEXT_SIZE))
                .text_color(theme::text_2())
                .child(format!(
                    "{} de {}",
                    control.selected.len(),
                    control.options.len()
                )),
        )
        .child(control.picker.clone())
        .into_any_element()
}

impl Render for SettingRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut text = RowText::new(self.setting.label.clone(), self.setting.description.clone());
        text.error = self.problem();
        text.result = self.result.clone().map(SharedString::from);
        row(text, self.control_element(cx))
    }
}
