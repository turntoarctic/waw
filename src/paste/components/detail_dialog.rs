//! 卡片详情弹窗：显示完整文本 / 原图及元信息。

use gpui_kit::assets::IconName;
use gpui_kit::{
    BoxShadow, Context, Div, FontWeight, ImageSource, InteractiveElement as _, ObjectFit,
    ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    div, img, px, rgba,
};

use super::super::PasteRoot;
use super::super::actions;
use super::super::model::{ClipKind, current_time_ms, format_age, kind_of};
use crate::ui::theme::*;
use crate::ui::widgets::icon;

pub fn render(
    root: &PasteRoot,
    viewport_width: f32,
    viewport_height: f32,
    cx: &mut Context<PasteRoot>,
) -> Stateful<Div> {
    let Some(item_id) = root.detail_item else {
        return div().id("card-detail-empty");
    };
    let (item, kind, preview, thumb) = {
        let mut shared = root.overlay.lock().unwrap();
        let paste = &mut shared.paste;
        let Some(item) = paste.items.iter().find(|item| item.id == item_id).cloned() else {
            return div().id("card-detail-empty");
        };
        let preview = paste.preview_of(&item).to_string();
        let kind = kind_of(&item);
        let thumb = if kind == ClipKind::Image {
            paste.thumbs.ensure(&item)
        } else {
            None
        };
        (item, kind, preview, thumb)
    };

    let detail = match kind {
        ClipKind::Image => thumb
            .as_ref()
            .map(|thumb| format!("{} × {}", thumb.width, thumb.height))
            .unwrap_or_else(|| "图片".to_string()),
        _ => format!("{} 字符", preview.chars().count()),
    };
    let meta = format!(
        "{} · {} · {}{}",
        kind.label(),
        format_age(item.ts, current_time_ms()),
        detail,
        if item.pinned { " · 已置顶" } else { "" }
    );
    let width = (viewport_width - 80.).clamp(320., 640.);
    let dialog_max_height = (viewport_height - 28.).max(200.);
    let body_max_height = (viewport_height - 158.).max(80.);

    let body = if let Some(thumb) = thumb {
        div()
            .w_full()
            .flex()
            .justify_center()
            .rounded(px(12.))
            .overflow_hidden()
            .bg(rgba(0xE8E0D3FF))
            .child(
                img(ImageSource::Render(thumb.image.clone()))
                    .max_w(px(width - 32.))
                    .max_h(px(body_max_height - 8.))
                    .object_fit(ObjectFit::Contain),
            )
    } else {
        div()
            .w_full()
            .text_size(px(13.5))
            .line_height(px(21.))
            .text_color(rgba(TEXT_PRIMARY))
            .child(preview)
    };

    div()
        .id("card-detail-overlay")
        .occlude()
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0x15162C73))
        .child(
            div()
                .w(px(width))
                .max_h(px(dialog_max_height))
                .p(px(14.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .rounded(px(18.))
                .overflow_hidden()
                .bg(rgba(CARD_BODY))
                .border_1()
                .border_color(rgba(BORDER_STRONG))
                .shadow(vec![
                    BoxShadow::new(px(0.), px(14.), ink(0x15162C66))
                        .blur_radius(px(32.))
                        .spread_radius(px(-8.)),
                ])
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgba(TEXT_PRIMARY))
                                .child("条目详情"),
                        )
                        .child(
                            div()
                                .id("close-card-detail")
                                .size(px(26.))
                                .rounded_full()
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_color(rgba(TEXT_SECONDARY))
                                .hover(|style| style.bg(rgba(HOVER)).text_color(rgba(TEXT_PRIMARY)))
                                .child(icon(IconName::X, 14.))
                                .on_click(cx.listener(|this, _ev, _window, cx| {
                                    actions::close_card_detail(this, cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgba(TEXT_MUTED))
                        .child(meta),
                )
                .child(
                    div()
                        .id("card-detail-scroll")
                        .max_h(px(body_max_height))
                        .overflow_y_scroll()
                        .track_scroll(&root.detail_scroll)
                        .child(body),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(rgba(TEXT_MUTED))
                        .child("按 Esc 或点击右上角关闭"),
                ),
        )
}
