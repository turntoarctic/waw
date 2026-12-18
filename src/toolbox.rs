//! 工具箱主窗口：手机小组件式的双列交错看板。
//!
//! 四个功能卡片（剪贴板 / 截图 / OCR / 密码管理）外观尺寸接近，左右两列各两张，
//! 右列下移一点形成错落布局；左上角不再放标题和图标。
//! 窗口使用自绘标题栏（拖拽 + 最小化/最大化/关闭），关闭后由托盘继续保活。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::{
    ClickEvent, Context, Div, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window,
    WindowControlArea, div, px, rgba,
};

use crate::overlay::{self, Overlay};
use crate::store::Store;
use crate::ui::theme::gradient;
use crate::ui::widgets::icon;

const SHELL: u32 = 0xF4F1EAFF;
const INK: u32 = 0x29251FFF;
const INK_SOFT: u32 = 0x686055FF;

pub struct Toolbox {
    store: Arc<Mutex<Store>>,
    pause: Arc<AtomicBool>,
    overlay: Arc<Mutex<Overlay>>,
    clipboard_settings_open: bool,
    notice: Option<&'static str>,
    notice_epoch: u64,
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
            clipboard_settings_open: false,
            notice: None,
            notice_epoch: 0,
        }
    }

    fn monitoring(&self) -> bool {
        !self.pause.load(Ordering::Relaxed)
    }

    fn show_notice(&mut self, text: &'static str, cx: &mut Context<Self>) {
        self.notice_epoch = self.notice_epoch.wrapping_add(1);
        let epoch = self.notice_epoch;
        self.notice = Some(text);
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1800))
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if this.notice_epoch == epoch {
                        this.notice = None;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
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
    let knob_left = if monitoring { px(24.) } else { px(3.) };
    div()
        .id("toggle-monitor")
        .relative()
        .w(px(48.))
        .h(px(27.))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .bg(rgba(if monitoring { 0x63E5A3D9 } else { 0xFFFFFF33 }))
        .child(
            div()
                .absolute()
                .top(px(3.))
                .left(knob_left)
                .size(px(21.))
                .rounded_full()
                .bg(rgba(0xFFFFFFFF)),
        )
}

fn stat(value: usize, label: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(0.))
        .child(
            div()
                .text_size(px(23.))
                .font_weight(FontWeight::BOLD)
                .line_height(px(26.))
                .text_color(rgba(0xFFFFFFFF))
                .child(value.to_string()),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(rgba(0xFFFFFFB8))
                .child(label),
        )
}

fn primary_button(id: &'static str, label: &'static str, icon_name: IconName) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(32.))
        .px(px(11.))
        .rounded_full()
        .flex()
        .items_center()
        .gap(px(6.))
        .flex_shrink_0()
        .cursor_pointer()
        .bg(rgba(0xFFFFFFFF))
        .text_color(rgba(0x2E2B58FF))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|style| style.bg(rgba(0xEDF1FFFF)))
        .active(|style| style.bg(rgba(0xDDE6FFFF)))
        .child(icon(icon_name, 13.))
        .child(label)
}

fn ghost_button(id: &'static str, label: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(28.))
        .px(px(8.))
        .rounded_full()
        .flex()
        .items_center()
        .flex_shrink_0()
        .cursor_pointer()
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgba(0xFFFFFFD6))
        .hover(|style| style.bg(rgba(0xFFFFFF1F)).text_color(rgba(0xFFFFFFFF)))
        .child(label)
}

fn soft_button(id: SharedString, label: &'static str, strong: bool) -> Stateful<Div> {
    let button = div()
        .id(id)
        .h(px(28.))
        .px(px(11.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .cursor_pointer()
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgba(INK));
    let button = if strong {
        button.bg(rgba(0xFFFFFFCC))
    } else {
        button.bg(rgba(0xFFFFFF66))
    };
    button
        .hover(|style| style.bg(rgba(0xFFFFFFE6)))
        .active(|style| style.bg(rgba(0xFFFFFF99)))
        .child(label)
}

struct DevWidgetSpec {
    name: &'static str,
    description: &'static str,
    icon_name: IconName,
    from: u32,
    to: u32,
    accent: u32,
    id_prefix: &'static str,
    notice: &'static str,
}

fn dev_widget(spec: DevWidgetSpec, cx: &mut Context<Toolbox>) -> Div {
    let DevWidgetSpec {
        name,
        description,
        icon_name,
        from,
        to,
        accent,
        id_prefix,
        notice,
    } = spec;
    let start = soft_button(
        SharedString::from(format!("start-{id_prefix}")),
        "启动",
        true,
    )
    .on_click(cx.listener(move |this, _ev, _window, cx| this.show_notice(notice, cx)));
    let settings = soft_button(
        SharedString::from(format!("settings-{id_prefix}")),
        "设置",
        false,
    )
    .on_click(cx.listener(move |this, _ev, _window, cx| this.show_notice(notice, cx)));

    div()
        .w_full()
        .min_w(px(0.))
        .min_h(px(0.))
        .rounded(px(20.))
        .bg(gradient(145., from, to))
        .border_1()
        .border_color(rgba(0xFFFFFF99))
        .p(px(12.))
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
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(
                            div()
                                .size(px(30.))
                                .rounded(px(9.))
                                .bg(rgba(0xFFFFFF99))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(rgba(accent))
                                .child(icon(icon_name, 16.)),
                        )
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgba(INK))
                                .child(name),
                        ),
                )
                .child(
                    div()
                        .h(px(20.))
                        .px(px(7.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .bg(rgba(0xFFFFFF80))
                        .text_size(px(9.5))
                        .text_color(rgba(0x6F6659FF))
                        .child("开发中"),
                ),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(rgba(0x6C6458C9))
                .truncate()
                .child(description),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(start)
                .child(settings),
        )
}

impl Render for Toolbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let monitoring = self.monitoring();
        let settings_open = self.clipboard_settings_open;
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

        let mut drag_area = div()
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .window_control_area(WindowControlArea::Drag);
        if let Some(notice) = self.notice {
            drag_area = drag_area.child(
                div()
                    .text_size(px(11.))
                    .text_color(rgba(INK_SOFT))
                    .child(notice),
            );
        }

        let header = div()
            .h(px(44.))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px(px(12.))
            .child(drag_area)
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

        let clipboard_middle = if settings_open {
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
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
                )
                .child(
                    ghost_button("clear-history", "清空历史").on_click(cx.listener(
                        |this, _ev, _window, cx| {
                            let _ = this.store.lock().unwrap().clear();
                            this.overlay.lock().unwrap().paste.clear();
                            cx.notify();
                        },
                    )),
                )
        } else {
            div()
                .flex()
                .items_end()
                .gap(px(24.))
                .child(stat(history_count, "条历史"))
                .child(stat(pinned_count, "条置顶"))
        };

        let clipboard_card = div()
            .relative()
            .w_full()
            .min_w(px(0.))
            .min_h(px(0.))
            .overflow_hidden()
            .rounded(px(20.))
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
                    .relative()
                    .size_full()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .p(px(12.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .size(px(32.))
                                            .rounded(px(9.))
                                            .bg(rgba(0xFFFFFF22))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_color(rgba(0xFFFFFFFF))
                                            .child(icon(IconName::Clipboard, 17.)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(0.))
                                            .child(
                                                div()
                                                    .text_size(px(14.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(rgba(0xFFFFFFFF))
                                                    .child("剪贴板"),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.))
                                                    .text_color(rgba(0xFFFFFFB8))
                                                    .child("最近复制，随手可取"),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .h(px(22.))
                                    .px(px(8.))
                                    .rounded_full()
                                    .bg(rgba(0xFFFFFF22))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(
                                        div().size(px(6.)).rounded_full().bg(rgba(if monitoring {
                                            0x63F7A3FF
                                        } else {
                                            0xFFD479FF
                                        })),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.))
                                            .text_color(rgba(0xFFFFFFFF))
                                            .child(if monitoring {
                                                "监听中"
                                            } else {
                                                "已暂停"
                                            }),
                                    ),
                            ),
                    )
                    .child(clipboard_middle)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                primary_button("open-panel", "打开面板", IconName::ArrowUpRight)
                                    .on_click(cx.listener(|this, _ev, _window, cx| {
                                        overlay::toggle(&this.overlay, cx);
                                    })),
                            )
                            .child(
                                ghost_button(
                                    "toggle-monitor",
                                    if monitoring {
                                        "暂停监听"
                                    } else {
                                        "启动监听"
                                    },
                                )
                                .on_click(cx.listener(
                                    |this, _ev, _window, cx| {
                                        let paused = !this.monitoring();
                                        this.pause.store(paused, Ordering::Relaxed);
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                ghost_button("toggle-settings", "设置").on_click(cx.listener(
                                    |this, _ev, _window, cx| {
                                        this.clipboard_settings_open =
                                            !this.clipboard_settings_open;
                                        cx.notify();
                                    },
                                )),
                            ),
                    ),
            );

        let password = dev_widget(
            DevWidgetSpec {
                name: "密码管理",
                description: "安全保存常用密码",
                icon_name: IconName::KeyRound,
                from: 0xFCEBDDFF,
                to: 0xF7D8C3FF,
                accent: 0xC36B28,
                id_prefix: "password",
                notice: "密码管理功能仍在开发中",
            },
            cx,
        );
        let screenshot = dev_widget(
            DevWidgetSpec {
                name: "截图",
                description: "截取屏幕区域",
                icon_name: IconName::Camera,
                from: 0xE2F1FFFF,
                to: 0xCFE4FFFF,
                accent: 0x2576D9,
                id_prefix: "screenshot",
                notice: "截图功能仍在开发中",
            },
            cx,
        );
        let ocr = dev_widget(
            DevWidgetSpec {
                name: "OCR",
                description: "识别图片中的文字",
                icon_name: IconName::ScanText,
                from: 0xE5F7ECFF,
                to: 0xCDEFE0FF,
                accent: 0x168B65,
                id_prefix: "ocr",
                notice: "OCR 功能仍在开发中",
            },
            cx,
        );

        let board_inner_height = (window.viewport_size().height.as_f32() - 44. - 12.).max(0.);
        // 所有卡片使用同一高度；右列整体下移 24px 形成交错，左列底部留出同宽的空隙。
        let card_height = ((board_inner_height - 24. - 10.) / 2.).max(130.);

        let left_column = div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(clipboard_card.h(px(card_height)))
            .child(password.h(px(card_height)));
        let right_column = div()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .pt(px(24.))
            .child(screenshot.h(px(card_height)))
            .child(ocr.h(px(card_height)));

        let board = div()
            .w_full()
            .max_w(px(1040.))
            .flex_1()
            .min_h(px(0.))
            .flex()
            .gap(px(10.))
            .px(px(12.))
            .pb(px(12.))
            .child(left_column)
            .child(right_column);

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
                    .child(board),
            )
    }
}
