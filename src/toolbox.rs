//! 工具箱主窗口：无标题文字与窗口按钮的小组件看板，顶部保留一条可拖拽区域。
//!
//! 左上是最大的天气卡（Open-Meteo 未来五天），右侧是 OCR / 密码管理，
//! 底部是剪贴板 / 截图；窗口失去焦点后关闭，双击托盘图标可再次唤出。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::{
    AppContext as _, Context, Div, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, WindowControlArea, div, px, rgba,
};

use crate::overlay::{self, Overlay};
use crate::store::Store;
use crate::ui::theme::gradient;
use crate::ui::widgets::icon;
use crate::weather::{self, WeatherDay, WeatherReport};

const SHELL: u32 = 0xF4F1EAFF;
const INK: u32 = 0x29251FFF;
const INK_SOFT: u32 = 0x686055FF;

#[derive(Clone)]
enum WeatherState {
    Loading,
    Ready(WeatherReport),
    Error(String),
}

pub struct Toolbox {
    store: Arc<Mutex<Store>>,
    pause: Arc<AtomicBool>,
    overlay: Arc<Mutex<Overlay>>,
    weather: WeatherState,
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
            weather: WeatherState::Loading,
            notice: None,
            notice_epoch: 0,
        }
    }

    fn monitoring(&self) -> bool {
        !self.pause.load(Ordering::Relaxed)
    }

    /// 新窗口打开时优先复用 TTL 内的天气缓存；缓存失效才发请求。
    pub fn ensure_weather(&mut self, cx: &mut Context<Self>) {
        if let Some(report) = weather::cached_beijing() {
            self.weather = WeatherState::Ready(report);
            cx.notify();
        } else {
            self.refresh_weather(cx);
        }
    }

    /// 点击天气卡时强制请求最新天气并更新缓存。
    pub fn refresh_weather(&mut self, cx: &mut Context<Self>) {
        self.weather = WeatherState::Loading;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async { weather::fetch_beijing() })
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    this.weather = match result {
                        Ok(report) => WeatherState::Ready(report),
                        Err(error) => WeatherState::Error(error),
                    };
                    cx.notify();
                });
            }
        })
        .detach();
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

fn dev_widget(spec: DevWidgetSpec, cx: &mut Context<Toolbox>) -> Stateful<Div> {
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
    let card_id = SharedString::from(format!("card-{id_prefix}"));

    div()
        .id(card_id)
        .cursor_pointer()
        .on_click(cx.listener(move |this, _ev, _window, cx| this.show_notice(notice, cx)))
        .w_full()
        .min_w(px(0.))
        .min_h(px(0.))
        .rounded(px(20.))
        .bg(gradient(145., from, to))
        .border_1()
        .border_color(rgba(0xFFFFFF99))
        .p(px(10.))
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
}

fn weather_icon(code: u32) -> IconName {
    match code {
        0 => IconName::Sun,
        1..=3 => IconName::CloudSun,
        45 | 48 => IconName::CloudFog,
        51..=57 => IconName::CloudDrizzle,
        61..=67 | 80..=82 => IconName::CloudRain,
        71..=77 | 85 | 86 => IconName::CloudSnow,
        95..=99 => IconName::CloudLightning,
        _ => IconName::Cloud,
    }
}

fn weather_day(day: &WeatherDay, accent: u32) -> Div {
    div()
        .flex_1()
        .min_w(px(0.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(1.))
        .child(
            div()
                .text_size(px(10.5))
                .text_color(rgba(INK_SOFT))
                .child(day.label),
        )
        .child(icon(weather_icon(day.code), 25.).text_color(rgba(accent)))
        .child(
            div()
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgba(INK))
                .child(format!(
                    "{}° / {}°",
                    day.max.round() as i32,
                    day.min.round() as i32
                )),
        )
        .child(
            div()
                .text_size(px(9.5))
                .text_color(rgba(INK_SOFT))
                .child(day.date.clone()),
        )
}

fn weather_card(weather: &WeatherState, cx: &mut Context<Toolbox>) -> Stateful<Div> {
    let accent = 0x2469A8;
    let subtitle = match weather {
        WeatherState::Ready(report) => format!("{} · 未来五天", report.city),
        _ => "北京 · 未来五天".to_string(),
    };
    let body = match weather {
        WeatherState::Loading => div()
            .h(px(86.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .text_size(px(11.))
            .text_color(rgba(INK_SOFT))
            .child(icon(IconName::LoaderCircle, 15.).text_color(rgba(accent)))
            .child("正在获取天气…"),
        WeatherState::Error(error) => div()
            .h(px(86.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(INK))
                    .child("天气获取失败"),
            )
            .child(
                div()
                    .text_size(px(9.5))
                    .text_color(rgba(INK_SOFT))
                    .truncate()
                    .child(format!("点击刷新重试 · {error}")),
            ),
        WeatherState::Ready(report) => {
            let mut forecast = div().h(px(86.)).w_full().flex().items_center().gap(px(2.));
            for (index, day) in report.days.iter().enumerate() {
                if index > 0 {
                    forecast = forecast.child(
                        div()
                            .w(px(1.))
                            .h(px(44.))
                            .flex_shrink_0()
                            .bg(rgba(0x2469A829)),
                    );
                }
                forecast = forecast.child(weather_day(day, accent));
            }
            forecast
        }
    };

    div()
        .id("card-weather")
        .cursor_pointer()
        .on_click(cx.listener(|this, _ev, _window, cx| this.refresh_weather(cx)))
        .w_full()
        .min_w(px(0.))
        .min_h(px(0.))
        .rounded(px(20.))
        .bg(gradient(145., 0xD9ECFFFF, 0xBFD9FFFF))
        .border_1()
        .border_color(rgba(0xFFFFFF99))
        .p(px(10.))
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.))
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
                                .child(icon(IconName::CloudSun, 16.)),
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
                                        .text_color(rgba(INK))
                                        .child("天气"),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(rgba(INK_SOFT))
                                        .child(subtitle),
                                ),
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
                        .text_size(px(8.5))
                        .text_color(rgba(0x4B6786FF))
                        .child("Open-Meteo"),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .child(body),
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
            .h(px(12.))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .child(drag_area);

        let clipboard_middle = div()
            .flex()
            .items_end()
            .gap(px(24.))
            .child(stat(history_count, "条历史"))
            .child(stat(pinned_count, "条置顶"));

        let clipboard_card =
            div()
                .id("card-clipboard")
                .cursor_pointer()
                .on_click(cx.listener(|this, _ev, _window, cx| {
                    overlay::toggle(&this.overlay, cx);
                }))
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
                        .p(px(10.))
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
                                        .child(div().size(px(6.)).rounded_full().bg(rgba(
                                            if monitoring { 0x63F7A3FF } else { 0xFFD479FF },
                                        )))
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
                        .child(clipboard_middle),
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
        let weather_card = weather_card(&self.weather, cx);

        let viewport = window.viewport_size();
        let gap = 12.;
        let board_width = viewport.width.as_f32().min(820.);
        let board_inner_width = (board_width - gap * 2.).max(0.);
        let board_inner_height = (viewport.height.as_f32() - 12. - gap).max(0.);
        let top_height = ((board_inner_height - gap) * 0.56).max(150.);
        let bottom_height = (board_inner_height - gap - top_height).max(100.);
        let weather_width = ((board_inner_width - gap) * 0.60).round().max(360.);
        let right_width = (board_inner_width - gap - weather_width).max(220.);
        let right_card_height = ((top_height - gap) / 2.).max(80.);
        let bottom_width = ((board_inner_width - gap) / 2.).round();

        // 布局：左侧大天气（五天）；右侧上下两个小卡（OCR、密码）；底部剪贴板 + 截图。
        let top = div()
            .w_full()
            .flex()
            .gap(px(gap))
            .child(weather_card.w(px(weather_width)).h(px(top_height)))
            .child(
                div()
                    .w(px(right_width))
                    .h(px(top_height))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(gap))
                    .child(ocr.w_full().h(px(right_card_height)))
                    .child(password.w_full().h(px(right_card_height))),
            );
        let bottom = div()
            .w_full()
            .flex()
            .gap(px(gap))
            .child(clipboard_card.w(px(bottom_width)).h(px(bottom_height)))
            .child(screenshot.w(px(bottom_width)).h(px(bottom_height)));

        let board = div()
            .w_full()
            .max_w(px(820.))
            .flex_1()
            .min_h(px(0.))
            .flex()
            .flex_col()
            .gap(px(gap))
            .px(px(gap))
            .pb(px(gap))
            .child(top)
            .child(bottom);

        div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            // 外窗圆角 = 卡片 20px + 四周 12px 间距，和角上的卡片同心。
            .rounded(px(32.))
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
