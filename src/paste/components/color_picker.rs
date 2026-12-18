//! 分类圆点颜色的下拉 popover。

use gpui_kit::assets::IconName;
use gpui_kit::{
    BoxShadow, Context, FontWeight, InteractiveElement as _, MouseDownEvent, ParentElement as _,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, px, rgba,
};

use super::super::ColorPickerState;
use crate::ui::theme::*;
use crate::ui::widgets::icon;

/// 画一个浮动在指定屏幕坐标附近的颜色选择器。
/// 调用者需要把它挂在窗口根节点的 relative 容器下，避免被面板裁切。
pub fn render<T: 'static>(
    selected: u8,
    picker: ColorPickerState,
    id_prefix: &'static str,
    viewport: (f32, f32),
    cx: &mut Context<T>,
    on_select: impl Fn(&mut T, u8, &mut Window, &mut Context<T>) + Clone + 'static,
    on_close: impl Fn(&mut T, &mut Window, &mut Context<T>) + Clone + 'static,
) -> Stateful<gpui_kit::Div> {
    let (viewport_width, viewport_height) = viewport;
    let anchor_x = picker.x;
    let anchor_y = picker.y;
    let category_id = picker.category_id;
    let width = 224.;
    let per_row = 6usize;
    let row_count = CATEGORY_COLORS.len().div_ceil(per_row);
    let height = 70. + row_count.saturating_sub(1) as f32 * 32.;
    let x = anchor_x.min((viewport_width - width - 8.).max(8.)).max(8.);
    let below = anchor_y + 12.;
    let y = if below + height <= viewport_height - 8. {
        below
    } else {
        (anchor_y - height - 10.).max(8.)
    };

    let mut options = div().flex().flex_col().gap(px(6.)).w_full();
    for (row_index, colors) in CATEGORY_COLORS.chunks(per_row).enumerate() {
        let mut row = div().flex().items_center().justify_between().w_full();
        for (column, color) in colors.iter().enumerate() {
            let index = row_index * per_row + column;
            let active = selected as usize == index;
            let on_select = on_select.clone();
            let mut option = div()
                .id(gpui_kit::SharedString::from(format!(
                    "{id_prefix}-{category_id}-{index}"
                )))
                .size(px(26.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .cursor_pointer()
                .bg(rgba(*color))
                .border_2()
                .border_color(rgba(if active { ACCENT } else { 0x00000000 }))
                .hover(|style| style.border_color(rgba(0xFFFFFFFF)));
            if active {
                option = option.child(icon(IconName::Check, 13.).text_color(rgba(0xFFFFFFFF)));
            }
            row =
                row.child(option.on_click(cx.listener(move |this, _ev, window, cx| {
                    on_select(this, index as u8, window, cx)
                })));
        }
        options = options.child(row);
    }

    div()
        .id(gpui_kit::SharedString::from(format!(
            "{id_prefix}-popup-{category_id}"
        )))
        .occlude()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(width))
        .p(px(8.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .rounded(px(12.))
        .bg(rgba(CARD_BODY))
        .border_1()
        .border_color(rgba(BORDER_STRONG))
        .shadow(vec![
            BoxShadow::new(px(0.), px(8.), ink(0x2B262038))
                .blur_radius(px(20.))
                .spread_radius(px(-5.)),
            BoxShadow::new(px(0.), px(2.), ink(0x2B262020)).blur_radius(px(7.)),
        ])
        .on_mouse_down_out(
            cx.listener(move |this, _ev: &MouseDownEvent, window, cx| on_close(this, window, cx)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgba(TEXT_MUTED))
                        .child("选择圆点颜色"),
                )
                .child(
                    div()
                        .size(px(9.))
                        .rounded_full()
                        .bg(rgba(category_palette_color(selected))),
                ),
        )
        .child(options)
}
