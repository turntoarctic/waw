//! 设置 popover：挂在剪贴板窗口右上角省略号下方，不创建额外窗口。

use std::sync::atomic::Ordering;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::{
    BoxShadow, Context, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled as _, div, px, rgba,
};

use super::super::PasteRoot;
use super::super::actions;
use crate::ui::theme::*;
use crate::ui::widgets::icon;

fn category_color(id: i64) -> u32 {
    match id.rem_euclid(4) {
        0 => DOT_TEXT,
        1 => DOT_LINK,
        2 => DOT_IMAGE,
        _ => DOT_PINNED,
    }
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

/// 设置 popover 的绝对定位容器；由 view.rs 叠加在面板右上角。
pub fn render(root: &PasteRoot, cx: &mut Context<PasteRoot>) -> Div {
    let (categories, auto_close, pause) = {
        let shared = root.overlay.lock().unwrap();
        (
            shared.paste.categories.clone(),
            shared.auto_close,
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
    let auto_close_toggle = toggle("settings-auto-close-toggle", auto_close).on_click(cx.listener(
        |this, _ev, _window, cx| {
            let mut shared = this.overlay.lock().unwrap();
            shared.auto_close = !shared.auto_close;
            drop(shared);
            cx.notify();
        },
    ));

    let mut rows = div().flex().flex_col().gap(px(5.));
    for category in &categories {
        let id = category.id;
        let name = category.name.clone();
        let dot = div()
            .size(px(8.))
            .rounded_full()
            .flex_shrink_0()
            .bg(rgba(category_color(id)));
        if root.settings_rename_target == Some(id) {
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
                    .child(dot)
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .flex()
                            .items_center()
                            .child(
                                Input::new(&root.category_input)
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
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            let name = this.category_input.read(cx).value().to_string();
                            actions::commit_settings_rename(this, &name, cx);
                        })),
                    )
                    .child(
                        small_button(
                            format!("settings-cancel-category-{id}"),
                            "取消",
                            IconName::X,
                            false,
                        )
                        .on_click(cx.listener(|this, _ev, _window, cx| {
                            this.settings_rename_target = None;
                            this.settings_message = None;
                            cx.notify();
                        })),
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
                                actions::begin_settings_rename(this, id, name.clone(), window, cx);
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
                                actions::delete_settings_category(this, id, cx);
                            },
                        )),
                    ),
            );
        }
    }

    let empty = div()
        .w_full()
        .py(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.))
        .text_size(px(10.5))
        .text_color(rgba(TEXT_MUTED))
        .child(icon(IconName::Folder, 14.))
        .child("还没有自定义分类，使用顶部 + 新建");

    div()
        .absolute()
        .top(px(46.))
        .right(px(10.))
        .w(px(344.))
        .h(px(224.))
        .rounded(px(16.))
        .overflow_hidden()
        .flex()
        .flex_col()
        .bg(rgba(CARD_BODY))
        .border_1()
        .border_color(rgba(BORDER_STRONG))
        .shadow(vec![
            BoxShadow::new(px(0.), px(12.), ink(0x2B26202E))
                .blur_radius(px(28.))
                .spread_radius(px(-8.)),
            BoxShadow::new(px(0.), px(3.), ink(0x2B26201F)).blur_radius(px(10.)),
        ])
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
                        .on_click(cx.listener(|this, _ev, window, cx| {
                            actions::close_settings(this, window, cx);
                        })),
                ),
        )
        .child(
            div()
                .id("settings-popover-scroll")
                .flex_1()
                .min_h(px(0.))
                .flex()
                .flex_col()
                .gap(px(7.))
                .px(px(12.))
                .pb(px(10.))
                .overflow_y_scroll()
                .track_scroll(&root.settings_scroll)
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
                        .child(
                            div()
                                .text_size(px(9.5))
                                .text_color(rgba(TEXT_MUTED))
                                .child("重命名或删除自定义分类"),
                        ),
                )
                .child(if categories.is_empty() { empty } else { rows })
                .child(if let Some(message) = &root.settings_message {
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
        )
}
