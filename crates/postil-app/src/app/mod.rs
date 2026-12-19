//! The app shell: window, card state, worker wiring and the draggable grid.

mod body;
mod card;
mod cardui;
mod focus;
mod frame;
mod hub;
mod inputs;
mod menu;
mod notice;
mod startup;
mod view;
mod widgets;

use gpui::{App, AppContext, TaskExt, TitlebarOptions, WindowOptions};

pub use card::{ActiveNotice, CardState};
pub use hub::{DragStart, Hub};

const WINDOW_TITLE: &str = "postil";

fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(WINDOW_TITLE.into()),
            ..Default::default()
        }),
        app_id: Some("postil".into()),
        ..Default::default()
    }
}

pub fn run() {
    gpui_platform::application().run(|cx: &mut App| {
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
