use gpui_kit::{FontWeight, IntoElement, ParentElement as _, Styled as _, div, px, rgba};

use super::super::layout::{CONTENT_PADDING_X, FOOTER_HEIGHT, MOD_KEY};
use crate::ui::theme::*;
use crate::ui::widgets::*;

/// 底部只保留当前最常用的快捷键和选中位置；复制成功等反馈由浮动提示条展示。
pub fn render(position: Option<(usize, usize)>, compact: bool) -> impl IntoElement + use<> {
    let hints = if position.is_some() {
        let mut hints = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(shortcut(&["←", "→"], "选择"))
            .child(shortcut(&["Ctrl", "←", "→"], "切换分类"))
            .child(shortcut(&["Enter"], "复制"));
        if !compact {
            hints = hints
                .child(shortcut(&[MOD_KEY, "P"], "置顶"))
                .child(shortcut(&[MOD_KEY, "D"], "删除"));
        }
        hints
    } else {
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(shortcut(&["Ctrl", "←", "→"], "切换分类"))
            .child(shortcut(&["Esc"], "取消"))
    };

    let right = if let Some((position, total)) = position {
        div()
            .flex()
            .items_center()
            .gap(px(5.))
            .child(div().size(px(6.)).rounded_full().bg(rgba(ACCENT)))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(TEXT_SECONDARY))
                    .line_height(px(15.))
                    .child(format!("{position} / {total}")),
            )
            .child(
                div()
                    .text_size(px(10.5))
                    .text_color(rgba(TEXT_FAINT))
                    .line_height(px(14.))
                    .child("当前"),
            )
    } else {
        shortcut(&["Alt", "V"], "随时唤出")
    };

    div()
        .h(px(FOOTER_HEIGHT))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .px(px(CONTENT_PADDING_X))
        .border_t_1()
        .border_color(rgba(BORDER_SOFT))
        .child(hints)
        .child(right)
}
