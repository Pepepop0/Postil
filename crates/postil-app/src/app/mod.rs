//! The app shell: window, card state, worker wiring and the draggable grid.

mod activation;
mod body;
mod card;
mod cardui;
mod expand;
mod extension_settings;
mod focus;
mod frame;
mod header;
mod hub;
mod inputs;
mod menu;
mod notice;
mod notifier;
mod organize;
mod palette;
mod persist;
mod registry;
mod settings_dialog;
mod startup;
mod view;
mod widgets;

use crate::icons::Assets;
use crate::widgets::bind_keys;
use gpui::{App, AppContext, TaskExt, WindowDecorations, WindowOptions, px, size};

pub use card::{ActiveNotice, CardState};
pub use hub::{DragStart, Hub};
pub use registry::{Entry, Registry};

const WINDOW_TITLE: &str = "postil";
const MIN_WIDTH: f32 = 960.0;
const MIN_HEIGHT: f32 = 600.0;

fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: None,
        window_decorations: Some(WindowDecorations::Client),
        window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
        app_id: Some("postil".into()),
        ..Default::default()
    }
}

pub fn run() {
    gpui_platform::application()
        .with_assets(Assets)
        .run(|cx: &mut App| {
            bind_keys(cx);
            crate::settings::bind_keys(cx);
            crate::palette::bind_keys(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.open_window(window_options(), |window, cx| {
                // WORKAROUND(gpui-wayland-title): gpui ignores TitlebarOptions::title on Wayland at open.
                window.set_window_title(WINDOW_TITLE);
                cx.new(|cx| Hub::new(window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
