use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::animation::cubic_bezier;
use gpui_kit::{
    Animation, AnimationExt as _, BoxShadow, FontWeight, ParentElement as _, Styled as _, div, px,
    rgba,
};

use super::super::{Toast, ToastKind};
use crate::ui::theme::*;
use crate::ui::widgets::*;

/// 卡片区底部的浮动反馈条：回车复制后显示「复制成功」，写入失败时显示原因。
pub fn render(toast: &Toast, epoch: u64) -> gpui_kit::Div {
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

    let pill = div()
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
        );
    let pill = pill.with_animation(
        gpui_kit::SharedString::from(format!("clipboard-toast-{epoch}")),
        Animation::new(Duration::from_millis(210)).with_easing(cubic_bezier(0.22, 1.0, 0.36, 1.0)),
        |element, delta| element.opacity(delta).relative().top(px(8. * (1. - delta))),
    );

    // 外层保持 absolute；只对内部胶囊做位移，避免改变剪贴板列表的布局。
    div()
        .absolute()
        .left(px(0.))
        .right(px(0.))
        .bottom(px(8.))
        .flex()
        .justify_center()
        .child(pill)
}
