use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::{
    BoxShadow, Context, Focusable as _, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px, rgba,
};

use super::super::PasteRoot;
use super::super::actions;
use super::super::layout::HEADER_HEIGHT;
use super::super::model::Filter;
use crate::ui::theme::*;
use crate::ui::widgets::*;

pub struct HeaderProps<'a> {
    pub filter: Filter,
    pub query: &'a str,
}

fn tab_label(tab: Filter) -> &'static str {
    match tab {
        Filter::All => "剪贴板",
        _ => tab.label(),
    }
}

fn tab_color(tab: Filter) -> u32 {
    match tab {
        Filter::All => DOT_ALL,
        Filter::Text => DOT_TEXT,
        Filter::Link => DOT_LINK,
        Filter::Image => DOT_IMAGE,
        Filter::Pinned => DOT_PINNED,
    }
}

fn tab_icon(tab: Filter) -> IconName {
    match tab {
        Filter::All => IconName::Clock3,
        Filter::Text => IconName::Type,
        Filter::Link => IconName::Link,
        Filter::Image => IconName::Image,
        Filter::Pinned => IconName::Star,
    }
}

/// 顶部导航条，参考视频里的两种布局：
/// - 未搜索：搜索图标 + 带图标的当前分类胶囊 + 彩色圆点分类标签；
/// - 搜索中：展开的蓝色描边搜索框 + 只保留图标的彩色分类按钮。
pub fn render(
    root: &PasteRoot,
    window: &mut Window,
    cx: &mut Context<PasteRoot>,
    props: HeaderProps<'_>,
) -> impl IntoElement + use<> {
    let filter = props.filter;
    let query = props.query;
    let search_focused = root.search.focus_handle(cx).is_focused(window);
    let search_active = search_focused || !query.is_empty();

    if !search_active {
        let search_button = div()
            .id("open-search")
            .size(px(34.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_color(rgba(TEXT_PRIMARY))
            .hover(|style| style.bg(rgba(HOVER)))
            .child(icon(IconName::Search, 18.))
            .on_click(cx.listener(|this, _, window, cx| {
                actions::focus_search(this, window, cx);
            }));

        let mut tabs = div().flex().items_center().gap(px(8.));
        for tab in Filter::ALL {
            let active = tab == filter;
            let id: gpui_kit::SharedString = format!("filter-{}", tab_label(tab)).into();
            let button = if active {
                div()
                    .id(id)
                    .h(px(38.))
                    .px(px(14.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .cursor_pointer()
                    .bg(rgba(ACTIVE_PILL_BG))
                    .text_color(rgba(TEXT_PRIMARY))
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .hover(|style| style.bg(rgba(0xCFC1AAFF)))
                    .child(icon(tab_icon(tab), 16.))
                    .child(tab_label(tab))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        actions::select_filter(this, tab, cx);
                    }))
            } else {
                div()
                    .id(id)
                    .h(px(38.))
                    .px(px(8.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .cursor_pointer()
                    .text_color(rgba(TEXT_SECONDARY))
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .hover(|style| style.bg(rgba(HOVER)).text_color(rgba(TEXT_PRIMARY)))
                    .child(div().size(px(10.)).rounded_full().bg(rgba(tab_color(tab))))
                    .child(tab_label(tab))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        actions::select_filter(this, tab, cx);
                    }))
            };
            tabs = tabs.child(button);
        }

        return div()
            .h(px(HEADER_HEIGHT))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(14.))
            .child(search_button)
            .child(tabs);
    }

    // ===== 搜索展开态 =====
    let clear = if query.is_empty() {
        div().id("clear-search-empty").size(px(0.))
    } else {
        div()
            .id("clear-search")
            .size(px(22.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .cursor_pointer()
            .text_color(rgba(TEXT_SECONDARY))
            .hover(|style| style.bg(rgba(HOVER)).text_color(rgba(TEXT_PRIMARY)))
            .child(icon(IconName::X, 13.))
            .on_click(cx.listener(|this, _, window, cx| {
                actions::clear_search(this, window, cx);
            }))
    };

    let search_box = div()
        .id("search-field")
        .w(px(438.))
        .h(px(44.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(9.))
        .px(px(15.))
        .rounded_full()
        .bg(rgba(SEARCH_BG))
        .border_2()
        .border_color(rgba(ACCENT))
        .shadow(vec![
            BoxShadow::new(px(0.), px(3.), ink(0x168CF040))
                .blur_radius(px(12.))
                .spread_radius(px(-4.)),
        ])
        .text_color(rgba(TEXT_PRIMARY))
        .on_click(cx.listener(|this, _, window, cx| {
            actions::focus_search(this, window, cx);
        }))
        .child(icon(IconName::Search, 18.).text_color(rgba(TEXT_PRIMARY)))
        .child(
            div()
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
                        .text_size(px(14.))
                        .text_color(rgba(TEXT_PRIMARY)),
                ),
        )
        .child(clear)
        .child(icon(IconName::ListFilter, 16.).text_color(rgba(TEXT_MUTED)));

    let mut dots = div().flex().items_center().gap(px(5.));
    for tab in Filter::ALL {
        let active = tab == filter;
        let id: gpui_kit::SharedString = format!("category-dot-{}", tab_label(tab)).into();
        let marker = div()
            .size(px(11.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center();
        let marker = if tab == Filter::All {
            marker
                .size(px(20.))
                .child(icon(IconName::Clock3, 16.).text_color(rgba(TEXT_PRIMARY)))
        } else {
            marker.bg(rgba(tab_color(tab)))
        };
        let button = div()
            .id(id)
            .size(px(30.))
            .rounded_full()
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .cursor_pointer()
            .bg(if active {
                rgba(ACTIVE_PILL_BG)
            } else {
                rgba(0x00000000)
            })
            .hover(|style| style.bg(rgba(HOVER)))
            .child(marker)
            .on_click(cx.listener(move |this, _, _, cx| {
                actions::select_filter(this, tab, cx);
            }));
        dots = dots.child(button);
    }

    div()
        .h(px(HEADER_HEIGHT))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(14.))
        .child(search_box)
        .child(dots)
}
