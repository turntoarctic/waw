//! 工具箱主窗口：暖色小组件看板。
//!
//! 剪贴板是一个完整的小组件（包含状态、统计、监听开关与操作）；
//! 截图、OCR、密码管理作为当前已有的工具直接列出。
//! 窗口使用自绘标题栏（拖拽 + 最小化/最大化/关闭），关闭后由托盘继续保活。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gpui_kit::assets::IconName;
use gpui_kit::{
    ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Stateful, StatefulInteractiveElement as _, Styled as _, Window, WindowControlArea, div,
    px, rgba,
};

use crate::overlay::{self, Overlay};
use crate::store::Store;
use crate::ui::theme::gradient;
use crate::ui::widgets::icon;

const SHELL: u32 = 0xF4F1EAFF;
const INK: u32 = 0x29251FFF;
const INK_SOFT: u32 = 0x686055FF;
const INK_FAINT: u32 = 0x968D80FF;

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

fn window_control_button(id: &'static str, icon_name: IconName, danger: bool) -> Stateful<Div> {
    let button = div()
        .id(id)
        .size(px(30.))
        .flex_shrink_0()
        .rounded(px(9.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(rgba(INK_SOFT));
    let button = if danger {
        button.hover(|style| style.bg(rgba(0xE5484DFF)).text_color(rgba(0xFFFFFFFF)))
    } else {
        button.hover(|style| style.bg(rgba(0xE7E1D6FF)).text_color(rgba(INK)))
    };
    button.child(icon(icon_name, 15.))
}

fn monitor_toggle(monitoring: bool) -> Stateful<Div> {
    let knob_left = if monitoring { px(27.) } else { px(4.) };
    div()
        .id("toggle-monitor")
        .relative()
        .w(px(54.))
        .h(px(30.))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .bg(rgba(if monitoring { 0x63E5A3D9 } else { 0xFFFFFF33 }))
        .child(
            div()
                .absolute()
                .top(px(4.))
                .left(knob_left)
                .size(px(22.))
                .rounded_full()
                .bg(rgba(0xFFFFFFFF)),
        )
}

fn stat(value: usize, label: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(1.))
        .child(
            div()
                .text_size(px(24.))
                .font_weight(FontWeight::BOLD)
                .line_height(px(28.))
                .text_color(rgba(0xFFFFFFFF))
                .child(value.to_string()),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(rgba(0xFFFFFFB8))
                .child(label),
        )
}

fn primary_button(id: &'static str, label: &'static str, icon_name: IconName) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(36.))
        .px(px(14.))
        .rounded_full()
        .flex()
        .items_center()
        .gap(px(7.))
        .cursor_pointer()
        .bg(rgba(0xFFFFFFFF))
        .text_color(rgba(0x2E2B58FF))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|style| style.bg(rgba(0xEDF1FFFF)))
        .active(|style| style.bg(rgba(0xDDE6FFFF)))
        .child(icon(icon_name, 15.))
        .child(label)
}

fn ghost_button(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(32.))
        .px(px(11.))
        .rounded_full()
        .flex()
        .items_center()
        .cursor_pointer()
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgba(0xFFFFFFD1))
        .hover(|style| style.bg(rgba(0xFFFFFF1F)).text_color(rgba(0xFFFFFFFF)))
        .child(label)
}

fn dev_widget(
    name: &'static str,
    description: &'static str,
    icon_name: IconName,
    from: u32,
    to: u32,
    accent: u32,
) -> Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .h_full()
        .rounded(px(22.))
        .bg(gradient(145., from, to))
        .border_1()
        .border_color(rgba(0xFFFFFF99))
        .p(px(15.))
        .flex()
        .flex_col()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .size(px(36.))
                        .rounded(px(11.))
                        .bg(rgba(0xFFFFFF99))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(rgba(accent))
                        .child(icon(icon_name, 18.)),
                )
                .child(
                    div()
                        .h(px(22.))
                        .px(px(8.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .bg(rgba(0xFFFFFF80))
                        .text_size(px(10.))
                        .text_color(rgba(0x6F6659FF))
                        .child("开发中"),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgba(INK))
                        .child(name),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgba(0x6C6458C9))
                        .truncate()
                        .child(description),
                ),
        )
}

impl Render for Toolbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let monitoring = self.monitoring();
        let (history_count, pinned_count) = {
            let store = self.store.lock().unwrap();
            let items = store.recent(2000).unwrap_or_default();
            (items.len(), items.iter().filter(|item| item.pinned).count())
        };

        let maximize_icon = if window.is_maximized() {
            IconName::WindowRestore
        } else {
            IconName::WindowMaximize
        };

        let header = div()
            .h(px(64.))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px(px(22.))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .size(px(38.))
                            .rounded(px(12.))
                            .bg(gradient(140., 0x2B3C86FF, 0x5967E8FF))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgba(0xFFFFFFFF))
                            .child(icon(IconName::Clipboard, 20.)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(0.))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgba(INK))
                                    .child("工具箱"),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(rgba(INK_FAINT))
                                    .child("桌面小组件 · 随手可取"),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(
                        window_control_button("win-minimize", IconName::WindowMinimize, false)
                            .on_click(cx.listener(|_, _: &ClickEvent, window, _| {
                                window.minimize_window();
                            })),
                    )
                    .child(
                        window_control_button("win-maximize", maximize_icon, false).on_click(
                            cx.listener(|_, _: &ClickEvent, window, _| {
                                window.zoom_window();
                            }),
                        ),
                    )
                    .child(
                        window_control_button("win-close", IconName::WindowClose, true).on_click(
                            cx.listener(|_, _: &ClickEvent, window, _| {
                                window.remove_window();
                            }),
                        ),
                    ),
            );

        let hero =
            div()
                .relative()
                .w_full()
                .h_full()
                .min_w(px(0.))
                .overflow_hidden()
                .rounded(px(24.))
                .bg(gradient(135., 0x25235AFF, 0x4C61D8FF))
                .child(
                    div()
                        .absolute()
                        .right(px(-70.))
                        .top(px(-95.))
                        .size(px(250.))
                        .rounded_full()
                        .bg(rgba(0xFFFFFF10)),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(70.))
                        .bottom(px(-140.))
                        .size(px(230.))
                        .rounded_full()
                        .bg(rgba(0x9AB5FF1A)),
                )
                .child(
                    div()
                        .relative()
                        .size_full()
                        .flex()
                        .flex_col()
                        .justify_between()
                        .p(px(18.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.))
                                        .child(
                                            div()
                                                .size(px(40.))
                                                .rounded(px(12.))
                                                .bg(rgba(0xFFFFFF22))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .text_color(rgba(0xFFFFFFFF))
                                                .child(icon(IconName::Clipboard, 20.)),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(1.))
                                                .child(
                                                    div()
                                                        .text_size(px(16.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(rgba(0xFFFFFFFF))
                                                        .child("剪贴板"),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(10.5))
                                                        .text_color(rgba(0xFFFFFFB8))
                                                        .child("最近复制，随手可取。"),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .h(px(26.))
                                        .px(px(9.))
                                        .rounded_full()
                                        .bg(rgba(0xFFFFFF22))
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(div().size(px(6.)).rounded_full().bg(rgba(
                                            if monitoring { 0x63F7A3FF } else { 0xFFD479FF },
                                        )))
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(rgba(0xFFFFFFFF))
                                                .child(if monitoring {
                                                    "监听中"
                                                } else {
                                                    "已暂停"
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_end()
                                .gap(px(28.))
                                .child(stat(history_count, "条历史"))
                                .child(stat(pinned_count, "条置顶")),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.))
                                        .child(
                                            primary_button(
                                                "open-panel",
                                                "打开面板",
                                                IconName::ArrowUpRight,
                                            )
                                            .on_click(
                                                cx.listener(|this, _ev, _window, cx| {
                                                    overlay::toggle(&this.overlay, cx);
                                                }),
                                            ),
                                        )
                                        .child(
                                            div()
                                                .h(px(30.))
                                                .px(px(8.))
                                                .rounded(px(8.))
                                                .bg(rgba(0xFFFFFF16))
                                                .flex()
                                                .items_center()
                                                .text_size(px(10.))
                                                .text_color(rgba(0xFFFFFFC9))
                                                .child("Alt + V"),
                                        )
                                        .child(ghost_button("clear-history", "清空历史").on_click(
                                            cx.listener(|this, _ev, _window, cx| {
                                                let _ = this.store.lock().unwrap().clear();
                                                this.overlay.lock().unwrap().paste.clear();
                                                cx.notify();
                                            }),
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .text_size(px(11.))
                                                .text_color(rgba(0xFFFFFFC9))
                                                .child("自动记录"),
                                        )
                                        .child(monitor_toggle(monitoring).on_click(cx.listener(
                                            |this, _ev, _window, cx| {
                                                let paused = !this.monitoring();
                                                this.pause.store(paused, Ordering::Relaxed);
                                                cx.notify();
                                            },
                                        ))),
                                ),
                        ),
                );

        let tools_row = div()
            .w_full()
            .h(px(154.))
            .flex_shrink_0()
            .flex()
            .gap(px(14.))
            .child(dev_widget(
                "截图",
                "截取屏幕区域",
                IconName::Camera,
                0xE2F1FFFF,
                0xCFE4FFFF,
                0x2576D9,
            ))
            .child(dev_widget(
                "OCR",
                "识别图片中的文字",
                IconName::ScanText,
                0xE5F7ECFF,
                0xCDEFE0FF,
                0x168B65,
            ))
            .child(dev_widget(
                "密码管理",
                "安全保存常用密码",
                IconName::KeyRound,
                0xFCEBDDFF,
                0xF7D8C3FF,
                0xC36B28,
            ));

        let body = div()
            .w_full()
            .max_w(px(1040.))
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .px(px(22.))
            .pt(px(2.))
            .pb(px(22.))
            .child(div().w_full().flex_1().min_h(px(200.)).flex().child(hero))
            .child(tools_row);

        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgba(SHELL))
            .text_color(rgba(INK))
            .child(header)
            .child(
                div()
                    .w_full()
                    .flex_1()
                    .min_h(px(0.))
                    .flex()
                    .justify_center()
                    .child(body),
            )
    }
}
