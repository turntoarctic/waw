use gpui_kit::assets::IconName;
use gpui_kit::{
    BoxShadow, Context, FontWeight, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, rgba,
};

use super::super::PasteRoot;
use super::super::actions;
use super::super::model::Filter;
use crate::ui::theme::*;
use crate::ui::widgets::*;

/// 没有可展示条目时的占位视图。区分「没有历史」「搜索无结果」「筛选无结果」三种原因。
pub fn render(
    _root: &PasteRoot,
    _window: &mut Window,
    cx: &mut Context<PasteRoot>,
    query: &str,
    filter: Filter,
    active_category: Option<i64>,
    total_items: usize,
) -> impl IntoElement + use<> {
    let (icon_name, title, description): (IconName, &str, String) = if total_items == 0 {
        (
            IconName::ClipboardCopy,
            "还没有剪贴板记录",
            "复制任意文本、链接或图片，它会自动出现在这里。".to_string(),
        )
    } else if !query.trim().is_empty() {
        (
            IconName::Search,
            "没有找到匹配内容",
            "换个关键词，或清除当前的搜索条件再试试。".to_string(),
        )
    } else if active_category.is_some() {
        (
            IconName::Inbox,
            "这个分类还是空的",
            "把剪贴板卡片拖到分类名称上，或右键卡片选择「移动」把它放进来。".to_string(),
        )
    } else if filter != Filter::All {
        (
            IconName::Inbox,
            "当前筛选没有内容",
            "切换到全部类型，或复制新的内容后再回来看看。".to_string(),
        )
    } else {
        (
            IconName::Inbox,
            "剪贴板里没有未分类内容",
            "卡片都归类了，切换到自定义分类查看；也可以把卡片拖回剪贴板。".to_string(),
        )
    };

    let action = if !query.trim().is_empty() {
        Some(("empty-clear-search", "清除搜索", None))
    } else if (filter != Filter::All || active_category.is_some()) && total_items > 0 {
        Some(("empty-show-all", "查看剪贴板", Some(Filter::All)))
    } else {
        None
    };

    let mut content = div()
        .w_full()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .child(
            div()
                .size(px(52.))
                .rounded(px(17.))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(ACCENT_SOFT))
                .border_1()
                .border_color(rgba(0x168CF033))
                .text_color(rgba(ACCENT_LIGHT))
                .shadow(vec![
                    BoxShadow::new(px(0.), px(10.), ink(ACCENT_GLOW))
                        .blur_radius(px(26.))
                        .spread_radius(px(-12.)),
                ])
                .child(icon(icon_name, 23.)),
        )
        .child(
            div()
                .mt(px(4.))
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgba(TEXT_PRIMARY))
                .line_height(px(20.))
                .child(title),
        )
        .child(
            div()
                .max_w(px(420.))
                .text_size(px(12.))
                .text_color(rgba(TEXT_MUTED))
                .line_height(px(18.))
                .text_center()
                .child(description),
        );

    if let Some((id, label, target_filter)) = action {
        let button = if let Some(filter) = target_filter {
            secondary_button(id, label, IconName::LayoutGrid).on_click(cx.listener(
                move |this, _, _, cx| {
                    actions::select_filter(this, filter, cx);
                },
            ))
        } else {
            secondary_button(id, label, IconName::X).on_click(cx.listener(|this, _, window, cx| {
                actions::clear_search(this, window, cx);
            }))
        };
        content = content.child(div().mt(px(8.)).w(px(148.)).flex().child(button));
    }

    content
}
