//! Vertical bars over a track: the timesheet of the week.

use gpui::{AnyElement, IntoElement, ParentElement, Styled, div, px};
use postil_host::BarsSpec;

use crate::theme;

const TRACK_HEIGHT: f32 = 96.0;
const BAR_GAP: f32 = 10.0;
const COLUMN_GAP: f32 = 6.0;

/// Each bar's height as a fraction of the track: proportional to the larger of the goal and the
/// biggest value, so a goal that was met fills the track and a missed one leaves room.
pub fn bar_fractions(spec: &BarsSpec) -> Vec<f32> {
    let largest = spec
        .bars
        .iter()
        .map(|bar| bar.value)
        .fold(0.0_f32, f32::max);
    let scale = spec.goal.unwrap_or(0.0).max(largest);
    if scale <= 0.0 {
        return vec![0.0; spec.bars.len()];
    }
    spec.bars
        .iter()
        .map(|bar| (bar.value / scale).clamp(0.0, 1.0))
        .collect()
}

pub fn bars_view(spec: &BarsSpec) -> AnyElement {
    let fractions = bar_fractions(spec);
    let columns = spec.bars.iter().zip(fractions).map(|(bar, fraction)| {
        let color = bar
            .color
            .as_deref()
            .and_then(theme::palette_color)
            .unwrap_or_else(theme::accent);
        let label_color = if bar.highlight {
            theme::text()
        } else {
            theme::muted()
        };
        div()
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(COLUMN_GAP))
            .child(
                div()
                    .text_size(px(theme::META_TEXT_SIZE))
                    .text_color(theme::muted())
                    .child(bar.caption.clone().unwrap_or_default()),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(TRACK_HEIGHT))
                    .rounded(px(theme::RADIUS_CONTROL))
                    .bg(theme::bg_field())
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(TRACK_HEIGHT * fraction))
                            .rounded(px(theme::RADIUS_CONTROL))
                            .bg(color),
                    ),
            )
            .child(
                div()
                    .text_size(px(theme::META_TEXT_SIZE))
                    .text_color(label_color)
                    .font_weight(if bar.highlight {
                        theme::WEIGHT_SEMIBOLD
                    } else {
                        gpui::FontWeight::NORMAL
                    })
                    .child(bar.label.clone()),
            )
    });
    div()
        .flex()
        .gap(px(BAR_GAP))
        .w_full()
        .children(columns)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use postil_host::Bar;

    use super::*;

    fn bar(value: f32) -> Bar {
        Bar {
            label: String::new(),
            value,
            caption: None,
            color: None,
            highlight: false,
        }
    }

    #[test]
    fn heights_scale_to_max_or_goal() {
        let spec = BarsSpec {
            bars: vec![bar(8.0), bar(4.0), bar(0.0)],
            goal: None,
        };
        assert_eq!(bar_fractions(&spec), [1.0, 0.5, 0.0]);
        let with_goal = BarsSpec {
            goal: Some(16.0),
            ..spec
        };
        assert_eq!(bar_fractions(&with_goal), [0.5, 0.25, 0.0]);
        let over = BarsSpec {
            bars: vec![bar(20.0), bar(10.0)],
            goal: Some(8.0),
        };
        assert_eq!(bar_fractions(&over), [1.0, 0.5]);
    }
}
