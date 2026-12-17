//! 工具箱主窗口。剪贴板是当前启用的工具，其余工具暂时只显示占位卡。
//! 视觉改造优先做悬浮的剪贴板面板；这里保留原来简洁的工具列表骨架。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::button::Button;
use gpui_kit::component::switch::Switch;
use gpui_kit::{
    Context, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _,
    Window, WindowControlArea, div, hsla, px, rgba,
};

use crate::overlay::{self, Overlay};
use crate::store::Store;

pub struct Toolbox {
    store: Arc<Mutex<Store>>,
    pause: Arc<AtomicBool>,
    overlay: Arc<Mutex<Overlay>>,
}

impl Toolbox {
    pub fn new(
        store: Arc<Mutex<Store>>,
        pause: Arc<AtomicBool>,
        overlay: Arc<Mutex<Overlay>>,
    ) -> Self {
        Self {
            store,
            pause,
            overlay,
        }
    }

    fn monitoring(&self) -> bool {
        !self.pause.load(Ordering::Relaxed)
    }
}

/// 开发中工具的灰色占位卡。
fn dev_card(name: &str, bg: Hsla, fg: Hsla) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .flex_1()
        .p_3()
        .rounded(px(12.))
        .bg(bg)
        .text_color(fg)
        .child(div().text_size(px(14.)).child(name.to_string()))
        .child(div().text_size(px(12.)).child("开发中"))
}

impl Render for Toolbox {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let monitoring = self.monitoring();
        let c = cx.theme().colors;
        let muted_fg = hsla(0., 0., 0.52, 1.);
        let disabled_bg = hsla(0., 0., 0.94, 1.);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.background)
            .text_color(c.foreground)
            // 自定义头部：状态点 + 标题（可拖动窗口）+ 隐藏按钮，替代系统标题栏。
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .pt_3()
                    .pb_1()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(10.))
                                    .h(px(10.))
                                    .rounded_full()
                                    .bg(if monitoring {
                                        rgba(0x22C55EFF)
                                    } else {
                                        rgba(0xD4D4D8FF)
                                    }),
                            )
                            .child(div().text_size(px(17.)).child("工具箱")),
                    )
                    .child(Button::new("hide-win").label("隐藏").on_click(cx.listener(
                        |_, _ev, window, _cx| {
                            window.minimize_window();
                        },
                    ))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_4()
                    .pt_2()
                    // 剪贴板主卡
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_4()
                            .rounded(px(12.))
                            .bg(c.secondary)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .child(div().text_size(px(15.)).child("剪贴板"))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .text_color(if monitoring {
                                                hsla(142., 0.71, 0.40, 1.)
                                            } else {
                                                muted_fg
                                            })
                                            .child(if monitoring {
                                                "监听中"
                                            } else {
                                                "已暂停"
                                            }),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(muted_fg)
                                    .child("复制任何内容自动收进历史 · Alt+V 唤出面板"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .child(Button::new("open-panel").label("打开面板").on_click(
                                        cx.listener(|this, _ev, _window, cx| {
                                            overlay::toggle(&this.overlay, cx);
                                        }),
                                    ))
                                    .child(
                                        Button::new("clear-history").label("清空历史").on_click(
                                            cx.listener(|this, _ev, _window, cx| {
                                                let _ = this.store.lock().unwrap().clear();
                                                this.overlay.lock().unwrap().paste.clear();
                                                cx.notify();
                                            }),
                                        ),
                                    ),
                            ),
                    )
                    // 开发中工具
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .child(dev_card("截图", disabled_bg, muted_fg))
                            .child(dev_card("OCR", disabled_bg, muted_fg))
                            .child(dev_card("密码管理", disabled_bg, muted_fg)),
                    )
                    // 设置
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_4()
                            .rounded(px(12.))
                            .bg(c.secondary)
                            .child(div().text_size(px(13.)).child("设置"))
                            .child(
                                Switch::new("toggle-monitor")
                                    .label("监听剪贴板")
                                    .checked(monitoring)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        let paused = !this.monitoring();
                                        this.pause.store(paused, Ordering::Relaxed);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
    }
}
