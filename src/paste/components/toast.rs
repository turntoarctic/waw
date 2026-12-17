use gpui_kit::assets::IconName;
use gpui_kit::{
    BoxShadow, FontWeight, IntoElement, ParentElement as _, Styled as _, div, px, rgba,
};

use super::super::layout::FOOTER_HEIGHT;
use super::super::{Toast, ToastKind};
use crate::ui::theme::*;
use crate::ui::widgets::*;

/// 卡片区底部的浮动反馈条：回车复制后显示「复制成功」，写入失败时显示原因。
pub fn render(toast: &Toast) -> impl IntoElement + use<> {
    let (foreground, background, border, icon_name, glow) = match toast.kind {
        ToastKind::Success => (
            SUCCESS,
            SUCCESS_BG,
            SUCCESS_BORDER,
            IconName::CircleCheck,
            0x6EE7A840,
        ),
        ToastKind::Error => (
            DANGER,
            DANGER_BG,
            DANGER_BORDER,
            IconName::CircleAlert,
            0xFF6B6B40,
        ),
    };

    div()
        .absolute()
        .left(px(0.))
        .right(px(0.))
        .bottom(px(FOOTER_HEIGHT + 8.))
        .flex()
        .justify_center()
        .child(
            div()
                .h(px(32.))
                .px(px(12.))
                .rounded_full()
                .flex()
                .items_center()
                .gap(px(6.))
                .bg(rgba(background))
                .border_1()
                .border_color(rgba(border))
                .text_color(rgba(foreground))
                .shadow(vec![
                    BoxShadow::new(px(0.), px(8.), ink(glow))
                        .blur_radius(px(22.))
                        .spread_radius(px(-8.)),
                    BoxShadow::new(px(0.), px(3.), ink(0x00000059)).blur_radius(px(12.)),
                ])
                .child(icon(icon_name, 14.))
                .child(
                    div()
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(15.))
                        .child(toast.text.clone()),
                ),
        )
}
