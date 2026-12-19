//! Images referenced by Markdown: confined path checks, a decoded-image cache over a
//! read-only file port, and the element that draws them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, Image, ImageFormat,
    InspectorElementId, IntoElement, LayoutId, ParentElement, Pixels, Size, Style, Styled, Window,
    div, px, size,
};
use postil_host::FileReader;

use crate::theme;

mod menu;
mod open;

pub use menu::{Action, ImageBlock, MenuEntry, copy_action, open_action, popup, viewer_entries};

/// Launches the desktop viewer on a file.
pub type Opener = Rc<dyn Fn(&Path) -> Result<(), String>>;

/// A missing file is looked up again after this long.
const RETRY_AFTER: Duration = Duration::from_secs(2);

/// Read-only access to the files an image path points into.
pub trait AssetReader {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String>;
}

impl AssetReader for FileReader {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        FileReader::read(self, path)
    }
}

#[derive(Clone)]
pub enum Lookup {
    Ready(Arc<Image>),
    Missing,
    /// URL, absolute path or `..`: never read.
    Refused,
}

enum Slot {
    Ready(Arc<Image>),
    Missing(Instant),
}

/// Shared by every image of a card; cheap to clone.
#[derive(Clone)]
pub struct ImageStore {
    reader: Rc<dyn AssetReader>,
    cache: Rc<RefCell<HashMap<String, Slot>>>,
    scratch: Rc<open::Scratch>,
    opener: Opener,
}

impl ImageStore {
    pub fn new(reader: Rc<dyn AssetReader>) -> Self {
        Self {
            reader,
            cache: Rc::default(),
            scratch: Rc::new(open::Scratch::default_base()),
            opener: open::xdg_opener(),
        }
    }

    pub fn lookup(&self, path: &str) -> Lookup {
        if !is_safe_path(path) {
            return Lookup::Refused;
        }
        match self.cache.borrow().get(path) {
            Some(Slot::Ready(image)) => return Lookup::Ready(image.clone()),
            Some(Slot::Missing(at)) if at.elapsed() < RETRY_AFTER => return Lookup::Missing,
            _ => {}
        }
        let slot = self.load(path);
        let lookup = match &slot {
            Slot::Ready(image) => Lookup::Ready(image.clone()),
            Slot::Missing(_) => Lookup::Missing,
        };
        self.cache.borrow_mut().insert(path.to_string(), slot);
        lookup
    }

    fn load(&self, path: &str) -> Slot {
        match self.reader.read(path) {
            Ok(Some(bytes)) if !bytes.is_empty() => {
                let format = detect_format(path, &bytes);
                Slot::Ready(Arc::new(Image::from_bytes(format, bytes)))
            }
            _ => Slot::Missing(Instant::now()),
        }
    }

    /// Makes a just-pasted image visible before the extension has stored it.
    pub fn remember(&self, path: &str, image: Image) {
        let slot = Slot::Ready(Arc::new(image));
        self.cache.borrow_mut().insert(path.to_string(), slot);
    }
}

/// Relative, no `..`, no scheme (`http://`, `data:`), no backslash, no NUL.
pub fn is_safe_path(path: &str) -> bool {
    let scheme = path
        .split('/')
        .next()
        .is_some_and(|first| first.contains(':'));
    !path.is_empty()
        && !scheme
        && !path.starts_with('/')
        && !path.contains(['\\', '\0'])
        && path.split('/').all(|part| part != "..")
}

fn detect_format(path: &str, bytes: &[u8]) -> ImageFormat {
    let ext = path.rsplit('.').next().unwrap_or_default().to_lowercase();
    match ext.as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "webp" => ImageFormat::Webp,
        "gif" => ImageFormat::Gif,
        "svg" => ImageFormat::Svg,
        "bmp" => ImageFormat::Bmp,
        "tif" | "tiff" => ImageFormat::Tiff,
        _ => sniff_format(bytes),
    }
}

fn sniff_format(bytes: &[u8]) -> ImageFormat {
    match bytes {
        [0xff, 0xd8, ..] => ImageFormat::Jpeg,
        [b'G', b'I', b'F', ..] => ImageFormat::Gif,
        [b'B', b'M', ..] => ImageFormat::Bmp,
        [b'R', b'I', b'F', b'F', ..] => ImageFormat::Webp,
        _ => ImageFormat::Png,
    }
}

/// File extension of a clipboard image, in the format it already has.
pub fn extension(format: ImageFormat) -> &'static str {
    match format {
        ImageFormat::Png => "png",
        ImageFormat::Jpeg => "jpg",
        ImageFormat::Webp => "webp",
        ImageFormat::Gif => "gif",
        ImageFormat::Svg => "svg",
        ImageFormat::Bmp => "bmp",
        ImageFormat::Tiff => "tiff",
    }
}

/// The picture, or the alt text (path for refused ones) when it cannot be shown.
pub fn image_view(store: Option<&ImageStore>, alt: &str, path: &str) -> AnyElement {
    let label = if alt.is_empty() { path } else { alt };
    let Some(store) = store else {
        return text_only(label);
    };
    match store.lookup(path) {
        Lookup::Ready(image) => FitImage { image }.into_any_element(),
        Lookup::Missing => placeholder(&format!("\u{1f5bc} {label}")),
        Lookup::Refused => text_only(label),
    }
}

fn text_only(label: &str) -> AnyElement {
    div()
        .text_color(theme::muted())
        .child(label.to_string())
        .into_any_element()
}

fn placeholder(label: &str) -> AnyElement {
    div()
        .px(px(10.0))
        .py(px(6.0))
        .rounded(px(theme::RADIUS_CONTROL))
        .bg(theme::code_block())
        .text_size(px(theme::SUBTITLE_TEXT_SIZE))
        .text_color(theme::faint())
        .child(label.to_string())
        .into_any_element()
}

/// An image scaled down to the width its parent offers, never scaled up.
struct FitImage {
    image: Arc<Image>,
}

impl IntoElement for FitImage {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for FitImage {
    type RequestLayoutState = Option<Arc<gpui::RenderImage>>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let data = self.image.clone().use_render_image(window, cx);
        let scale = window.scale_factor();
        let natural = data.as_ref().map(|data| {
            let device = data.size(0);
            size(
                px(device.width.0 as f32 / scale),
                px(device.height.0 as f32 / scale),
            )
        });
        let id = window.request_measured_layout(Style::default(), move |_, available, _, _| {
            let Some(natural) = natural else {
                return size(px(0.0), px(0.0));
            };
            fit(natural, available.width)
        });
        (id, data)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        data: &mut Self::RequestLayoutState,
        _: &mut (),
        window: &mut Window,
        _: &mut App,
    ) {
        let Some(data) = data.clone() else {
            return;
        };
        let radii = gpui::Corners::all(px(theme::RADIUS_CONTROL));
        // A frame that fails to upload is skipped; the next frame retries.
        let _ = window.paint_image(bounds, radii, data, 0, false);
    }
}

/// `natural` scaled to fit `available` width.
fn fit(natural: Size<Pixels>, available: gpui::AvailableSpace) -> Size<Pixels> {
    let limit = match available {
        gpui::AvailableSpace::Definite(width) => width,
        _ => natural.width,
    };
    if natural.width <= limit || natural.width <= px(0.0) {
        return natural;
    }
    size(limit, natural.height * (limit / natural.width))
}
