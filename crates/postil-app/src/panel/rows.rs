//! View model of the side panel: the nodes of the extension as plain row descriptors.

use gpui::Rgba;
use postil_host::Node;

use crate::theme;

/// Width of the panel including its right border.
pub const PANEL_WIDTH: f32 = 244.0;
/// Extra left space per `depth` level.
pub const INDENT: f32 = 16.0;

#[derive(Debug, Clone, PartialEq)]
pub struct PanelRow {
    pub id: String,
    pub label: String,
    pub indent: f32,
    /// Shown right-aligned and muted.
    pub count: Option<String>,
    /// The 6 px status dot, from the contract's palette.
    pub dot: Option<Rgba>,
    pub selected: bool,
    /// `Some(expanded)` when the next node is deeper, so the row has children to toggle.
    pub chevron: Option<bool>,
    pub drop_target: bool,
}

pub fn panel_rows(nodes: &[Node]) -> Vec<PanelRow> {
    nodes
        .iter()
        .enumerate()
        .map(|(ix, node)| {
            let has_children = nodes
                .get(ix + 1)
                .is_some_and(|next| next.depth > node.depth);
            PanelRow {
                id: node.id.clone(),
                label: node.label.clone(),
                indent: node.depth as f32 * INDENT,
                count: node.count.map(|count| count.to_string()),
                dot: node.dot.as_deref().and_then(theme::palette_color),
                selected: node.selected,
                chevron: has_children.then_some(node.expanded),
                drop_target: node.drop_target,
            }
        })
        .collect()
}
