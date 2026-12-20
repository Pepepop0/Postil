//! The two columns of an expanded card: list on the left, detail on the right.

use postil_host::Card;

const MIN_LIST: f32 = 380.0;
const MAX_LIST: f32 = 540.0;
const LIST_SHARE: f32 = 0.36;

/// How a card body is laid out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BodyColumns {
    Single,
    /// The list column is this wide; the detail takes the rest.
    Two {
        list: f32,
    },
}

impl BodyColumns {
    /// Two columns only when the card is expanded and has a detail; a compact card ignores it.
    pub fn for_card(card: &Card, expanded: bool, width: f32) -> Self {
        if expanded && !card.detail.is_empty() {
            return BodyColumns::Two {
                list: column_widths(width),
            };
        }
        BodyColumns::Single
    }
}

/// Width of the list column in a card `width` px wide: 380 to 540 px.
pub fn column_widths(width: f32) -> f32 {
    (width * LIST_SHARE).clamp(MIN_LIST, MAX_LIST)
}
