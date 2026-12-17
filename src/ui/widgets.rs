use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, Sizable as _};
use gpui_kit::{
    Div, ElementId, FontWeight, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled, div, px, rgba,
};

use super::theme::*;

pub fn icon(name: IconName, size: f32) -> Icon {
    Icon::new(name).with_size(px(size))
}

/// 小巧的键帽，用于卡片编号和底部快捷键提示。
pub fn keycap(label: impl Into<SharedString>) -> Div {
    div()
        .h(px(18.))
        .min_w(px(18.))
        .px(px(4.))
        .rounded(px(4.))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(KEYCAP_BG))
        .border_1()
        .border_color(rgba(KEYCAP_BORDER))
        .text_color(rgba(TEXT_SECONDARY))
        .text_size(px(10.))
        .font_weight(FontWeight::MEDIUM)
        .line_height(px(11.))
        .child(label.into())
}

/// 一组按键 + 动作文案，例如 `[Enter] 复制`。
pub fn shortcut(keys: &[&str], label: &'static str) -> Div {
    let mut row = div().flex().items_center().gap(px(3.));
    for key in keys {
        row = row.child(keycap(*key));
    }
    row.child(
        div()
            .text_size(px(10.5))
            .text_color(rgba(TEXT_MUTED))
            .child(label),
    )
}

pub fn secondary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_name: IconName,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(34.))
        .flex_1()
        .min_w(px(0.))
        .rounded(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .bg(rgba(SURFACE_3))
        .border_1()
        .border_color(rgba(BORDER_STRONG))
        .text_color(rgba(TEXT_PRIMARY))
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|style| style.bg(rgba(0x333A4BFF)).border_color(rgba(0xFFFFFF3D)))
        .active(|style| style.bg(rgba(0x232836FF)))
        .child(icon(icon_name, 14.))
        .child(label.into())
}
