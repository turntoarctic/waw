use gpui_kit::{IntoElement, ParentElement as _, Styled as _, div, px, rgba};

use super::super::layout::{CONTENT_PADDING_X, FOOTER_HEIGHT, MOD_KEY};
use crate::ui::theme::*;
use crate::ui::widgets::*;

/// 底部只保留当前最常用的快捷键；复制成功等反馈由浮动提示条展示。
pub fn render(has_items: bool, compact: bool) -> impl IntoElement + use<> {
    let hints = if has_items {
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

    div()
        .h(px(FOOTER_HEIGHT))
        .w_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(CONTENT_PADDING_X))
        .border_t_1()
        .border_color(rgba(BORDER_SOFT))
        .child(hints)
}
