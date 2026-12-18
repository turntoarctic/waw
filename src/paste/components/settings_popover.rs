//! 设置 popover：独立的透明顶层窗口，锚定在剪贴板窗口右上角省略号附近。
//! 因为是独立窗口，它不会被剪贴板窗口边界裁切，可以翻到按钮上方显示。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::animation::cubic_bezier;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    Animation, AnimationExt as _, AppContext as _, BoxShadow, ClickEvent, Context, Div, ElementId,
    Entity, FocusHandle, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, ScrollHandle, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px, rgba,
};

use super::super::ColorPickerState;
use super::super::model::Filter;
use super::color_picker;
use crate::overlay::Overlay;
use crate::ui::theme::*;
use crate::ui::widgets::icon;

pub struct SettingsPopover {
    overlay: Arc<Mutex<Overlay>>,
    rename_input: Entity<InputState>,
    rename_target: Option<i64>,
    color_picker: Option<ColorPickerState>,
    message: Option<SharedString>,
    focus_handle: FocusHandle,
    scroll: ScrollHandle,
    _subscription: Subscription,
}

fn small_button(
    id: impl Into<ElementId>,
    label: &'static str,
    icon_name: IconName,
    danger: bool,
) -> Stateful<Div> {
    let mut button = div()
        .id(id)
        .h(px(25.))
        .px(px(6.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .gap(px(3.))
        .flex_shrink_0()
        .cursor_pointer()
        .text_size(px(10.5))
        .font_weight(FontWeight::MEDIUM);
    if danger {
        button = button
            .text_color(rgba(DANGER))
            .bg(rgba(DANGER_BG))
            .hover(|style| style.bg(rgba(0xF4DCD5FF)));
    } else {
        button = button
            .text_color(rgba(TEXT_SECONDARY))
            .bg(rgba(SURFACE_3))
            .hover(|style| style.bg(rgba(0xEFE4D2FF)).text_color(rgba(TEXT_PRIMARY)));
    }
    button.child(icon(icon_name, 12.)).child(label)
}

fn toggle(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let knob_left = if on { px(19.) } else { px(3.) };
    div()
        .id(id)
        .relative()
        .w(px(38.))
        .h(px(22.))
        .flex_shrink_0()
        .rounded_full()
        .cursor_pointer()
        .bg(rgba(if on { ACCENT } else { 0xC7BDADFF }))
        .child(
            div()
                .absolute()
                .top(px(3.))
                .left(knob_left)
                .size(px(16.))
                .rounded_full()
                .bg(rgba(0xFFFFFFFF)),
        )
}

fn setting_row(title: &'static str, subtitle: &'static str, control: impl IntoElement) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgba(TEXT_PRIMARY))
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .line_height(px(12.))
                        .text_color(rgba(TEXT_MUTED))
                        .child(subtitle),
                ),
        )
        .child(control)
}

impl SettingsPopover {
    pub fn new(overlay: Arc<Mutex<Overlay>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        crate::acrylic::apply(window);
        crate::window_shape::apply_rounded(window, 16.);
        let rename_input = cx.new(|cx| InputState::new(window, cx).placeholder("分类名称"));
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let subscription = cx.subscribe(
            &rename_input,
            move |this: &mut SettingsPopover,
                  state: Entity<InputState>,
                  event: &InputEvent,
                  cx: &mut Context<SettingsPopover>| match event {
                InputEvent::PressEnter { .. } if this.rename_target.is_some() => {
                    let name = state.read(cx).value().to_string();
                    this.commit_rename(&name, cx);
                }
                InputEvent::Change if this.rename_target.is_some() => cx.notify(),
                _ => {}
            },
        );
        Self {
            overlay,
            rename_input,
            rename_target: None,
            color_picker: None,
            message: None,
            focus_handle,
            scroll: ScrollHandle::new(),
            _subscription: subscription,
        }
    }

    fn refresh_clipboard(&self, cx: &mut Context<Self>) {
        let handle = self.overlay.lock().unwrap().window;
        if let Some(handle) = handle {
            let _ = handle.update(cx, |_, window, _| window.refresh());
        }
    }

    fn begin_rename(&mut self, id: i64, name: String, window: &mut Window, cx: &mut Context<Self>) {
        self.rename_target = Some(id);
        self.color_picker = None;
        self.message = None;
        self.rename_input.update(cx, |state, cx| {
            state.set_value(name, window, cx);
            state.select_all(window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    fn commit_rename(&mut self, raw_name: &str, cx: &mut Context<Self>) {
        let Some(category_id) = self.rename_target else {
            return;
        };
        let raw_name = raw_name.trim();
        let base_name: String = if raw_name.is_empty() {
            "新分类".to_string()
        } else {
            raw_name.chars().take(24).collect()
        };
        let (current_name, existing_names) = {
            let shared = self.overlay.lock().unwrap();
            let current_name = shared
                .paste
                .categories
                .iter()
                .find(|category| category.id == category_id)
                .map(|category| category.name.clone())
                .unwrap_or_default();
            let existing_names = shared
                .paste
                .categories
                .iter()
                .filter(|category| category.id != category_id)
                .map(|category| category.name.clone())
                .collect::<Vec<_>>();
            (current_name, existing_names)
        };
        let mut name = base_name.clone();
        if existing_names.contains(&name) {
            let mut suffix = 2usize;
            loop {
                let candidate = format!("{base_name} {suffix}");
                if !existing_names.contains(&candidate) {
                    name = candidate;
                    break;
                }
                suffix += 1;
            }
        }
        if name != current_name {
            let store = self.overlay.lock().unwrap().store.clone();
            let renamed = store.lock().unwrap().rename_category(category_id, &name);
            match renamed {
                Ok(_) => {
                    let mut shared = self.overlay.lock().unwrap();
                    if let Some(category) = shared
                        .paste
                        .categories
                        .iter_mut()
                        .find(|category| category.id == category_id)
                    {
                        category.name = name;
                    }
                    drop(shared);
                    self.message = Some("已保存分类名称".into());
                }
                Err(error) => {
                    self.message = Some(format!("保存失败：{error}").into());
                    cx.notify();
                    return;
                }
            }
        }
        self.rename_target = None;
        self.color_picker = None;
        self.refresh_clipboard(cx);
        cx.notify();
    }

    fn delete_category(&mut self, category_id: i64, cx: &mut Context<Self>) {
        let store = self.overlay.lock().unwrap().store.clone();
        let member_ids = self
            .overlay
            .lock()
            .unwrap()
            .paste
            .category_items
            .get(&category_id)
            .cloned()
            .unwrap_or_default();
        let deleted = store.lock().unwrap().delete_category(category_id);
        match deleted {
            Ok(Some(removed_items)) => {
                let mut shared = self.overlay.lock().unwrap();
                shared
                    .paste
                    .categories
                    .retain(|category| category.id != category_id);
                shared.paste.category_items.remove(&category_id);
                // 分类删除后其成员条目也已从 SQLite 删除，必须同步移出内存列表，
                // 否则它们会以「未分类」身份重新出现在剪贴板里。
                shared.paste.remove_items(&member_ids);
                if shared.paste.active_category == Some(category_id) {
                    shared.paste.active_category = None;
                    shared.paste.filter = Filter::All;
                    shared.paste.selected = 0;
                }
                drop(shared);
                if self.rename_target == Some(category_id) {
                    self.rename_target = None;
                }
                if self
                    .color_picker
                    .is_some_and(|picker| picker.category_id == category_id)
                {
                    self.color_picker = None;
                }
                self.message = Some(if removed_items > 0 {
                    format!("已删除分类及其中的 {removed_items} 条数据").into()
                } else {
                    "已删除分类".into()
                });
                self.refresh_clipboard(cx);
            }
            Ok(None) => self.message = Some("分类不存在，可能已被删除".into()),
            Err(error) => self.message = Some(format!("删除失败：{error}").into()),
        }
        cx.notify();
    }

    fn set_color(&mut self, category_id: i64, color: u8, cx: &mut Context<Self>) {
        let store = self.overlay.lock().unwrap().store.clone();
        match store.lock().unwrap().set_category_color(category_id, color) {
            Ok(true) => {
                if let Some(category) = self
                    .overlay
                    .lock()
                    .unwrap()
                    .paste
                    .categories
                    .iter_mut()
                    .find(|category| category.id == category_id)
                {
                    category.color = color;
                }
                self.color_picker = None;
                self.message = Some("已更新分类颜色".into());
                self.refresh_clipboard(cx);
            }
            Ok(false) => self.message = Some("分类不存在，可能已被删除".into()),
            Err(error) => self.message = Some(format!("颜色保存失败：{error}").into()),
        }
        cx.notify();
    }
}

impl Render for SettingsPopover {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (categories, auto_close, close_after_enter, pause) = {
            let shared = self.overlay.lock().unwrap();
            (
                shared.paste.categories.clone(),
                shared.auto_close,
                shared.close_after_enter,
                shared.pause.clone(),
            )
        };
        let monitoring = !pause.load(Ordering::Relaxed);
        let monitor_toggle = toggle("settings-monitor-toggle", monitoring).on_click(cx.listener(
            |this, _ev, _window, cx| {
                let pause = this.overlay.lock().unwrap().pause.clone();
                let paused = !pause.load(Ordering::Relaxed);
                pause.store(paused, Ordering::Relaxed);
                cx.notify();
            },
        ));
        let auto_close_toggle = toggle("settings-auto-close-toggle", auto_close).on_click(
            cx.listener(|this, _ev, _window, cx| {
                let mut shared = this.overlay.lock().unwrap();
                shared.auto_close = !shared.auto_close;
                drop(shared);
                cx.notify();
            }),
        );
        let close_after_enter_toggle = toggle("settings-enter-close-toggle", close_after_enter)
            .on_click(cx.listener(|this, _ev, _window, cx| {
                let (value, store) = {
                    let mut shared = this.overlay.lock().unwrap();
                    let value = !shared.close_after_enter;
                    shared.close_after_enter = value;
                    (value, shared.store.clone())
                };
                let _ = store
                    .lock()
                    .unwrap()
                    .set_setting("enter_closes_window", if value { "1" } else { "0" });
                cx.notify();
            }));

        let mut rows = div().flex().flex_col().gap(px(5.));
        for category in &categories {
            let id = category.id;
            let name = category.name.clone();
            let dot = div()
                .size(px(8.))
                .rounded_full()
                .flex_shrink_0()
                .bg(rgba(category_palette_color(category.color)));
            if self.rename_target == Some(id) {
                let picker_open = self
                    .color_picker
                    .is_some_and(|picker| picker.category_id == id);
                let color_trigger = div()
                    .id(format!("settings-color-trigger-{id}"))
                    .h(px(24.))
                    .px(px(4.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .bg(rgba(if picker_open { ACCENT_SOFT } else { SURFACE_3 }))
                    .hover(|style| style.bg(rgba(HOVER)))
                    .child(dot)
                    .child(icon(IconName::ChevronDown, 12.).text_color(rgba(TEXT_SECONDARY)))
                    .on_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
                        let position = event.position();
                        if this
                            .color_picker
                            .is_some_and(|picker| picker.category_id == id)
                        {
                            this.color_picker = None;
                        } else {
                            this.color_picker = Some(ColorPickerState {
                                category_id: id,
                                x: position.x.as_f32(),
                                y: position.y.as_f32(),
                            });
                        }
                        cx.notify();
                    }));
                rows = rows.child(
                    div()
                        .h(px(34.))
                        .px(px(7.))
                        .rounded(px(9.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .bg(rgba(CARD_BODY))
                        .border_1()
                        .border_color(rgba(ACCENT))
                        .child(color_trigger)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .h_full()
                                .flex()
                                .items_center()
                                .child(
                                    Input::new(&self.rename_input)
                                        .appearance(false)
                                        .bordered(false)
                                        .cleanable(false)
                                        .h_full()
                                        .w_full()
                                        .px(px(4.))
                                        .py_0()
                                        .text_size(px(12.))
                                        .text_color(rgba(TEXT_PRIMARY)),
                                ),
                        )
                        .child(
                            small_button(
                                format!("settings-save-category-{id}"),
                                "保存",
                                IconName::Check,
                                false,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    let name = this.rename_input.read(cx).value().to_string();
                                    this.commit_rename(&name, cx);
                                },
                            )),
                        )
                        .child(
                            small_button(
                                format!("settings-cancel-category-{id}"),
                                "取消",
                                IconName::X,
                                false,
                            )
                            .on_click(cx.listener(
                                |this, _ev, _window, cx| {
                                    this.rename_target = None;
                                    this.color_picker = None;
                                    this.message = None;
                                    cx.notify();
                                },
                            )),
                        ),
                );
            } else {
                rows = rows.child(
                    div()
                        .h(px(32.))
                        .px(px(7.))
                        .rounded(px(9.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .bg(rgba(CARD_BODY))
                        .border_1()
                        .border_color(rgba(BORDER_SOFT))
                        .child(dot)
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .overflow_hidden()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgba(TEXT_PRIMARY))
                                .child(name.clone()),
                        )
                        .child(
                            small_button(
                                format!("settings-rename-category-{id}"),
                                "重命名",
                                IconName::Pencil,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _ev, window, cx| {
                                    this.begin_rename(id, name.clone(), window, cx);
                                },
                            )),
                        )
                        .child(
                            small_button(
                                format!("settings-delete-category-{id}"),
                                "删除",
                                IconName::X,
                                true,
                            )
                            .on_click(cx.listener(
                                move |this, _ev, _window, cx| {
                                    this.delete_category(id, cx);
                                },
                            )),
                        ),
                );
            }
        }

        let empty = div()
            .w_full()
            .py(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(5.))
            .text_size(px(10.5))
            .text_color(rgba(TEXT_MUTED))
            .child(icon(IconName::Folder, 14.))
            .child("还没有自定义分类，使用顶部 + 新建");

        let mut rows_key = DefaultHasher::new();
        self.rename_target.hash(&mut rows_key);
        for category in &categories {
            category.id.hash(&mut rows_key);
            category.name.hash(&mut rows_key);
            category.color.hash(&mut rows_key);
        }
        let category_list = if categories.is_empty() { empty } else { rows }.with_animation(
            SharedString::from(format!("settings-category-rows-{:x}", rows_key.finish())),
            Animation::new(Duration::from_millis(160))
                .with_easing(cubic_bezier(0.22, 1.0, 0.36, 1.0)),
            |element, delta| element.opacity(delta).relative().top(px(4. * (1. - delta))),
        );

        let popup = div()
            .size_full()
            // 窗口外轮廓统一 16px 圆角。
            .rounded(px(16.))
            .overflow_hidden()
            .flex()
            .flex_col()
            .bg(rgba(WINDOW_SURFACE))
            .border_1()
            .border_color(rgba(BORDER_STRONG))
            .shadow(vec![
                BoxShadow::new(px(0.), px(12.), ink(0x2B26202E))
                    .blur_radius(px(28.))
                    .spread_radius(px(-8.)),
                BoxShadow::new(px(0.), px(3.), ink(0x2B26201F)).blur_radius(px(10.)),
            ])
            .track_focus(&self.focus_handle)
            .capture_key_down(
                cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    if ev.keystroke.key == "escape" {
                        if this.color_picker.is_some() {
                            this.color_picker = None;
                            cx.notify();
                            cx.stop_propagation();
                            return;
                        }
                        window.remove_window();
                        cx.stop_propagation();
                    }
                }),
            )
            .child(
                div()
                    .h(px(38.))
                    .px(px(12.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(TEXT_PRIMARY))
                            .child("设置"),
                    )
                    .child(
                        div()
                            .id("close-settings")
                            .size(px(24.))
                            .rounded_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .text_color(rgba(TEXT_SECONDARY))
                            .hover(|style| style.bg(rgba(HOVER)).text_color(rgba(TEXT_PRIMARY)))
                            .child(icon(IconName::X, 13.))
                            .on_click(cx.listener(|_this, _ev, window, _cx| {
                                window.remove_window();
                            })),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(9.))
                    .px(px(12.))
                    .child(setting_row(
                        "启动监听",
                        "自动记录新复制的剪贴板内容",
                        monitor_toggle,
                    ))
                    .child(setting_row(
                        "失焦自动隐藏",
                        "点击窗口外部时收起剪贴板",
                        auto_close_toggle,
                    ))
                    .child(setting_row(
                        "回车复制后关闭窗口",
                        "选中条目按回车复制成功后直接收起面板",
                        close_after_enter_toggle,
                    ))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.))
                                    .child(
                                        div()
                                            .text_size(px(12.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgba(TEXT_PRIMARY))
                                            .child("清空剪贴板历史"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(9.5))
                                            .text_color(rgba(TEXT_MUTED))
                                            .child("删除全部历史与置顶项，保留自定义分类"),
                                    ),
                            )
                            .child(
                                small_button(
                                    "clear-clipboard-history",
                                    "清空",
                                    IconName::Trash,
                                    true,
                                )
                                .on_click(cx.listener(
                                    |this, _ev, _window, cx| {
                                        let store = this.overlay.lock().unwrap().store.clone();
                                        let _ = store.lock().unwrap().clear();
                                        this.overlay.lock().unwrap().paste.clear();
                                        this.message = Some("已清空剪贴板历史".into());
                                        this.refresh_clipboard(cx);
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                    .child(div().w_full().h(px(1.)).bg(rgba(BORDER_SOFT)))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgba(TEXT_SECONDARY))
                                    .child("分类管理"),
                            )
                            .child(div().text_size(px(9.5)).text_color(rgba(TEXT_MUTED)).child(
                                if categories.len() > 5 {
                                    format!("共 {} 个 · 滚动查看更多", categories.len())
                                } else {
                                    "重命名或删除自定义分类".to_string()
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .id("settings-category-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(12.))
                    .child(category_list),
            )
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .px(px(12.))
                    .pt(px(6.))
                    .pb(px(12.))
                    .child(if let Some(message) = &self.message {
                        div()
                            .text_size(px(10.))
                            .text_color(rgba(TEXT_SECONDARY))
                            .child(message.clone())
                    } else {
                        div()
                            .text_size(px(9.5))
                            .text_color(rgba(TEXT_MUTED))
                            .child("设置与分类修改会立即保存。")
                    }),
            );

        let mut shell = div().relative().size_full().child(popup);
        if let Some(picker) = self.color_picker {
            let picker_category_id = picker.category_id;
            let selected = categories
                .iter()
                .find(|category| category.id == picker.category_id)
                .map(|category| category.color)
                .unwrap_or(0);
            let viewport = window.viewport_size();
            shell = shell.child(
                color_picker::render(
                    selected,
                    picker,
                    "settings-color-option",
                    (viewport.width.as_f32(), viewport.height.as_f32()),
                    cx,
                    move |this, color, _window, cx| this.set_color(picker_category_id, color, cx),
                    |this, _window, cx| {
                        this.color_picker = None;
                        cx.notify();
                    },
                )
                .with_animation(
                    SharedString::from(format!(
                        "settings-color-picker-{}-{}-{}",
                        picker.category_id,
                        picker.x.to_bits(),
                        picker.y.to_bits()
                    )),
                    Animation::new(Duration::from_millis(140))
                        .with_easing(cubic_bezier(0.22, 1.0, 0.36, 1.0)),
                    |element, delta| element.opacity(delta),
                ),
            );
        }
        shell.with_animation(
            "settings-popover-in",
            Animation::new(Duration::from_millis(210))
                .with_easing(cubic_bezier(0.22, 1.0, 0.36, 1.0)),
            |element, delta| {
                element
                    .opacity(delta)
                    .relative()
                    .top(px(10. * (1. - delta)))
            },
        )
    }
}
