//! The single place that defines colors, sizes and fonts of the UI.
//!
//! Solid dark look from the mockup README: `tokens` holds the hex values, `colors` the `Rgba`
//! functions, `metrics` radii, spacing and type sizes, `density` the row heights.

mod colors;
mod density;
mod metrics;
mod tokens;

use gpui::{App, Rgba, SharedString, rgba};

pub use colors::*;
pub use density::{Density, RowLines};
pub use metrics::*;
pub use tokens::*;

/// Families with real bold faces as separate files. Variable fonts (Adwaita Sans, Cantarell)
/// load as a single regular face in gpui, so they never get bold.
const SANS_FAMILIES: [&str; 3] = ["Noto Sans", "DejaVu Sans", "Bitstream Vera Sans"];

/// The UI font. gpui's default (".SystemUIFont") resolves to IBM Plex Sans; when that is not
/// installed it falls back to a font looked up at regular weight, which drops every bold.
pub fn font_family(cx: &App) -> SharedString {
    let installed = cx.text_system().all_font_names();
    let found = SANS_FAMILIES
        .iter()
        .find(|family| installed.iter().any(|name| name == *family));
    SharedString::from(found.copied().unwrap_or(".SystemUIFont"))
}

/// The color of a palette id; `None` for unknown ids.
pub fn palette_color(id: &str) -> Option<Rgba> {
    PALETTE
        .iter()
        .find(|(name, _)| *name == id)
        .map(|(_, rgb)| rgba(rgb << 8 | 0xff))
}
