use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    BoxShadow, Context, Focusable as _, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px, rgba,
};

use super::super::PasteRoot;
use super::super::actions;
use super::super::layout::{CONTENT_PADDING_X, HEADER_HEIGHT};
use super::super::model::Filter;
use crate::ui::theme::*;
use crate::ui::widgets::*;

pub struct HeaderProps<'a> {
    pub total_items: usize,
    pub has_more: bool,
    pub filter: Filter,
    pub counts: [(Filter, usize); 5],
    pub query: &'a str,
    pub compact: bool,
}

/// 头部：品牌、类型筛选、搜索框。搜索框聚焦样式来自窗口的真实焦点状态。
pub fn render(
    root: &PasteRoot,
    window: &mut Window,
    cx: &mut Context<PasteRoot>,
    props: HeaderProps<'_>,
) -> impl IntoElement + use<> {
    let HeaderProps {
        total_items,
        has_more,
        filter,
        counts,
        query,
        compact,
    } = props;
    let subtitle = if total_items == 0 {
        "等待你的第一次复制".to_string()
    } else if has_more {
        format!("{total_items}+ 条记录 · 最近优先")
    } else {
        format!("{total_items} 条记录 · 最近优先")
    };

    let brand = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .flex_shrink_0()
        .child(
            div()
                .size(px(30.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .bg(gradient(135., 0x9F8DFFFF, 0x5C8FFFFF))
                .text_color(rgba(0xFFFFFFFF))
                .shadow(vec![
                    BoxShadow::new(px(0.), px(4.), ink(0x8B7CFF59))
                        .blur_radius(px(11.))
                        .spread_radius(px(-4.)),
                ])
                .child(icon(IconName::Clipboard, 16.)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(0.))
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgba(TEXT_PRIMARY))
                        .line_height(px(18.))
                        .child("剪贴板"),
                )
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(rgba(TEXT_MUTED))
                        .line_height(px(12.))
                        .child(subtitle),
                ),
        );

    let mut tabs = div().flex().items_center().gap(px(2.));
    for (tab, count) in counts {
        let active = tab == filter;
        let id: gpui_kit::SharedString = format!("filter-{}", tab.label()).into();
        let button = div()
            .id(id)
            .h(px(28.))
            .px(px(7.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .gap(px(4.))
            .cursor_pointer()
            .text_size(px(11.5))
            .font_weight(if active {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::MEDIUM
            })
            .text_color(if active {
                rgba(ACCENT_LIGHT)
            } else {
                rgba(TEXT_MUTED)
            })
            .bg(if active {
                rgba(ACCENT_SOFT)
            } else {
                rgba(0x00000000)
            })
            .border_1()
            .border_color(if active {
                rgba(0x9B8EFF40)
            } else {
                rgba(0x00000000)
            })
            .hover(move |style| {
                if active {
                    style
                } else {
                    style.bg(rgba(HOVER)).text_color(rgba(TEXT_SECONDARY))
                }
            })
            .child(tab.label())
            .child(
                div()
                    .text_size(px(9.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if active {
                        rgba(ACCENT_LIGHT).opacity(0.78)
                    } else {
                        rgba(TEXT_FAINT)
                    })
                    .child(count.to_string()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                actions::select_filter(this, tab, cx);
            }));
        tabs = tabs.child(button);
    }

    let search_focus = root.search.focus_handle(cx);
    let search_focused = search_focus.is_focused(window);
    let search_width = if compact { 224. } else { 274. };

    let suffix = if query.is_empty() {
        div().flex().items_center().child(keycap("Esc"))
    } else {
        div().flex().items_center().child(
            div()
                .id("clear-search")
                .size(px(20.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_color(rgba(TEXT_MUTED))
                .hover(|style| style.bg(rgba(HOVER)).text_color(rgba(TEXT_PRIMARY)))
                .active(|style| style.opacity(0.72))
                .child(icon(IconName::X, 12.))
                .on_click(cx.listener(|this, _, window, cx| {
                    actions::clear_search(this, window, cx);
                })),
        )
    };

    let search_box = div()
        .id("search-field")
        .w(px(search_width))
        .h(px(32.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(9.))
        .rounded(px(9.))
        .bg(rgba(SEARCH_BG))
        .border_1()
        .border_color(if search_focused {
            rgba(ACCENT_BORDER)
        } else {
            rgba(BORDER)
        })
        .shadow(vec![
            BoxShadow::new(px(0.), px(1.), ink(0x00000033)).blur_radius(px(4.)),
        ])
        .hover(|style| style.border_color(rgba(0xFFFFFF36)))
        .on_click(cx.listener(|this, _, window, cx| {
            this.search.update(cx, |state, cx| state.focus(window, cx));
        }))
        .child(icon(IconName::Search, 14.).text_color(rgba(TEXT_MUTED)))
        .child(
            div()
                .relative()
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .flex()
                .items_center()
                .child(
                    Input::new(&root.search)
                        .appearance(false)
                        .bordered(false)
                        .cleanable(false)
                        .h_full()
                        .w_full()
                        .px_0()
                        .py_0()
                        .text_size(px(12.5))
                        .text_color(rgba(TEXT_PRIMARY)),
                )
                .when(query.is_empty(), |this| {
                    this.child(
                        div()
                            .absolute()
                            .left(px(0.))
                            .top(px(0.))
                            .h_full()
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .text_color(rgba(TEXT_FAINT))
                            .child("搜索剪贴板…"),
                    )
                }),
        )
        .child(suffix);

    div()
        .h(px(HEADER_HEIGHT))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(CONTENT_PADDING_X))
        .border_b_1()
        .border_color(rgba(BORDER_SOFT))
        .child(brand)
        .child(div().w(px(1.)).h(px(20.)).flex_shrink_0().bg(rgba(BORDER)))
        .child(tabs)
        .child(div().flex_1())
        .child(search_box)
}
