#![recursion_limit = "512"]

use gpui_kit::{component::label::Label, component::TitleBar, *};

mod clipboard;
mod overlay;
mod paste_bar;
mod platform;
mod store;

actions!(toolbox, [Quit]);

struct Toolbox;

impl Render for Toolbox {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(TitleBar::new().child(Label::new("工具箱")))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(Label::new("工具箱骨架")),
            )
    }
}

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None,
                        size(px(720.), px(480.)),
                        cx,
                    ))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("工具箱".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(|_| Toolbox),
            )
            .detach_and_log_err(cx);
        });
}
