use gpui::{
    App, AppContext, Application, Context, IntoElement, ParentElement, Render, Styled,
    TitlebarOptions, Window, WindowOptions, div, rgb,
};

struct Hello;

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .bg(rgb(0x1e1e2e))
            .text_color(rgb(0xcdd6f4))
            .child("Postil")
    }
}

fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Postil".into()),
            ..Default::default()
        }),
        app_id: Some("postil".into()),
        ..Default::default()
    }
}

fn main() {
    Application::new().run(|cx: &mut App| {
        cx.open_window(window_options(), |_, cx| cx.new(|_| Hello))
            .expect("failed to open window");
        cx.activate(true);
    });
}
