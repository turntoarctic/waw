#![recursion_limit = "512"]

mod clipboard;
mod overlay;
mod paste_bar;
mod platform;
mod store;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::TitleBar;
use gpui_kit::{
    div, px, rgba, AppContext, Context, IntoElement, InteractiveElement, ParentElement, Pixels,
    Render, Styled, Window,
};

use crate::overlay::{overlay_state, Overlay};
use crate::store::Store;

/// 工具箱主窗口：工具列表 + 各工具设置
struct Toolbox {
    store: Arc<Mutex<Store>>,
    pause: Arc<AtomicBool>,
    overlay: Arc<Mutex<Overlay>>,
}

impl Toolbox {
    fn monitoring(&self) -> bool {
        !self.pause.load(Ordering::Relaxed)
    }
}

fn tool_card(name: &str, status: &str, enabled: bool) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_3()
        .rounded(px(10.))
        .bg(if enabled {
            rgba(0x2A2A2EFF)
        } else {
            rgba(0x222226CC)
        })
        .text_color(if enabled {
            rgba(0xEEEEFFFF)
        } else {
            rgba(0x888888FF)
        })
        .child(Label::new(name.to_string()))
        .child(Label::new(status.to_string()))
}

impl Render for Toolbox {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let monitoring = self.monitoring();
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgba(0x1B1B1EFF))
            .child(TitleBar::new().child(Label::new("工具箱")))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(Label::new("工具"))
                    .child(
                        div().flex().flex_row().gap_3().child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    tool_card(
                                        "剪贴板",
                                        if monitoring { "监听中" } else { "已暂停" },
                                        true,
                                    ),
                                )
                                .child(
                                    Button::new("open-panel")
                                        .label("打开面板")
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            overlay::toggle(&this.overlay, cx);
                                        })),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .child(tool_card("截图", "开发中", false))
                            .child(tool_card("OCR", "开发中", false))
                            .child(tool_card("密码管理", "开发中", false)),
                    )
                    // 剪贴板设置
                    .child(Label::new("剪贴板设置"))
                    .child(
                        Switch::new("toggle-monitor")
                            .label(if monitoring { "监听剪贴板（开）" } else { "监听剪贴板（关）" })
                            .checked(monitoring)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                let paused = !this.monitoring();
                                this.pause.store(paused, Ordering::Relaxed);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("clear-history")
                            .label("清空历史")
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                let _ = this.store.lock().unwrap().clear();
                                this.overlay.lock().unwrap().items.clear();
                                cx.notify();
                            })),
                    ),
            )
    }
}

fn main() {
    let data_dir = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("gpui-toolbox");
    let _ = std::fs::create_dir_all(&data_dir);
    let store = Arc::new(Mutex::new(Store::open(&data_dir.join("toolbox.db")).expect("open db")));
    let pause = Arc::new(AtomicBool::new(false));
    let overlay = overlay_state(store.clone());

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            let store = store.clone();
            let pause = pause.clone();
            let overlay = overlay.clone();
            let task = gpui_kit::open_window(
                gpui_kit::WindowOptions {
                    window_bounds: Some(gpui_kit::WindowBounds::Windowed(
                        gpui_kit::Bounds::centered(None, gpui_kit::size(px(720.), px(480.)), cx),
                    )),
                    titlebar: Some(gpui_kit::TitlebarOptions {
                        title: Some("工具箱".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                move |_, cx| {
                    cx.new(|_| Toolbox { store, pause, overlay })
                },
            );
            cx.spawn(async move |cx| {
                if let Ok((handle, _)) = task.await {
                    // 关窗 = 最小化：应用常驻（托盘退出才是真退出）
                    let _ = handle.update(cx, |_, window, cx| {
                        window.on_window_should_close(cx, |window, _cx| {
                            window.minimize_window();
                            false
                        });
                    });
                }
            })
            .detach();
        });
}
