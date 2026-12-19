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

use gpui::{App, AppContext, Application, TitlebarOptions, WindowOptions};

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
    Application::new().run(|cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let window = cx
            .open_window(window_options(), |window, cx| {
                cx.new(|cx| Hub::new(window, cx))
            })
            .expect("failed to open window");
        // WORKAROUND(gpui-wayland-title): gpui ignores TitlebarOptions::title on Wayland at open.
        window
            .update(cx, |_, window, _| window.set_window_title(WINDOW_TITLE))
            .expect("window closed while starting");
        cx.activate(true);
    });
}
