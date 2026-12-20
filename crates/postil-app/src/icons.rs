//! The built-in line icons: SVG files embedded in the binary and served to gpui as assets.
//!
//! gpui's `svg` does not inherit the text color of its parent, so every icon is drawn with an
//! explicit color: forgetting it paints the glyph in the default (invisible) color.

use std::borrow::Cow;

use gpui::{AssetSource, Result, Rgba, SharedString, Styled, Svg, px, svg};

/// The asset path and the SVG source of `assets/icons/<name>.svg`.
macro_rules! embedded {
    ($name:literal) => {
        (
            concat!("icons/", $name, ".svg"),
            include_str!(concat!("../assets/icons/", $name, ".svg")),
        )
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Search,
    Settings,
    Bell,
    Minimize,
    Maximize,
    Restore,
    Close,
    ChevronDown,
    ChevronRight,
    Plus,
    Check,
    X,
    Folder,
    Puzzle,
    Collapse,
    Expand,
    Panel,
    Grip,
    Layout,
}

impl Icon {
    pub const ALL: [Icon; 19] = [
        Icon::Search,
        Icon::Settings,
        Icon::Bell,
        Icon::Minimize,
        Icon::Maximize,
        Icon::Restore,
        Icon::Close,
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::Plus,
        Icon::Check,
        Icon::X,
        Icon::Folder,
        Icon::Puzzle,
        Icon::Collapse,
        Icon::Expand,
        Icon::Panel,
        Icon::Grip,
        Icon::Layout,
    ];

    /// The icon whose file is `assets/icons/<name>.svg`, as manifests name it.
    pub fn named(name: &str) -> Option<Icon> {
        Icon::ALL.into_iter().find(|icon| {
            let file = icon.path().strip_prefix("icons/");
            file.and_then(|file| file.strip_suffix(".svg")) == Some(name)
        })
    }

    /// The asset path of the icon.
    pub fn path(self) -> &'static str {
        self.entry().0
    }

    fn entry(self) -> (&'static str, &'static str) {
        match self {
            Icon::Search => embedded!("search"),
            Icon::Settings => embedded!("settings"),
            Icon::Bell => embedded!("bell"),
            Icon::Minimize => embedded!("minimize"),
            Icon::Maximize => embedded!("maximize"),
            Icon::Restore => embedded!("restore"),
            Icon::Close => embedded!("close"),
            Icon::ChevronDown => embedded!("chevron-down"),
            Icon::ChevronRight => embedded!("chevron-right"),
            Icon::Plus => embedded!("plus"),
            Icon::Check => embedded!("check"),
            Icon::X => embedded!("x"),
            Icon::Folder => embedded!("folder"),
            Icon::Puzzle => embedded!("puzzle"),
            Icon::Collapse => embedded!("collapse"),
            Icon::Expand => embedded!("expand"),
            Icon::Panel => embedded!("panel"),
            Icon::Grip => embedded!("grip"),
            Icon::Layout => embedded!("layout"),
        }
    }
}

/// An icon of `size` px in `color`.
pub fn icon(icon: Icon, size: f32, color: Rgba) -> Svg {
    svg()
        .path(icon.path())
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// Serves the embedded icons; register it with `Application::with_assets`.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let found = Icon::ALL.into_iter().find(|icon| icon.path() == path);
        Ok(found.map(|icon| Cow::Borrowed(icon.entry().1.as_bytes())))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let listed = Icon::ALL
            .into_iter()
            .filter(|icon| icon.path().starts_with(path));
        Ok(listed.map(|icon| SharedString::from(icon.path())).collect())
    }
}
