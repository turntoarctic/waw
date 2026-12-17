use gpui_kit::assets::IconName;
use gpui_kit::prelude::{FluentBuilder as _, StyledImage as _};
use gpui_kit::{
    BoxShadow, ClickEvent, Context, FontWeight, ImageSource, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div,
    img, px, rgba,
};

use super::super::PasteRoot;
use super::super::actions;
use super::super::layout::{CARD_HEIGHT, CARD_RADIUS, CARD_WIDTH};
use super::super::model::ClipKind;
use super::super::thumbs::Thumb;
use crate::ui::theme::*;
use crate::ui::widgets::*;

pub struct CardModel {
    pub id: i64,
    pub variant: u64,
    pub preview: SharedString,
    pub kind: ClipKind,
    pub pinned: bool,
    pub age: SharedString,
    pub detail: Option<SharedString>,
    pub thumb: Option<Thumb>,
    pub selected: bool,
}

fn kind_icon(kind: ClipKind) -> IconName {
    match kind {
        ClipKind::Text => IconName::FileText,
        ClipKind::RichText => IconName::Layers,
        ClipKind::Link => IconName::Link,
        ClipKind::Image => IconName::Image,
    }
}

/// 只把颜色的 RGB 保留、替换为指定透明度，用来做同色系的浅色底。
fn tint(color: u32, alpha: u8) -> u32 {
    (color & 0xFFFFFF00) | alpha as u32
}

fn split_link(text: &str) -> (String, String) {
    let text = text.trim();
    let without_scheme = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
        .unwrap_or(text);
    match without_scheme.split_once('/') {
        Some((domain, path)) => (domain.to_string(), format!("/{path}")),
        None => (without_scheme.to_string(), String::new()),
    }
}

/// 一条 Paste 风格卡片：高饱和头部 + 内容预览 + 底部来源/标题信息。
pub fn render(model: &CardModel, cx: &mut Context<PasteRoot>) -> impl IntoElement + use<> {
    let palette = kind_palette(model.kind, model.variant);
    let id = model.id;

    let mut card = div()
        .id(SharedString::from(format!("clip-card-{id}")))
        .relative()
        .w(px(CARD_WIDTH))
        .h(px(CARD_HEIGHT))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .rounded(px(CARD_RADIUS))
        .overflow_hidden()
        .border_2()
        .bg(rgba(CARD_BODY))
        .text_color(rgba(TEXT_PRIMARY))
        .cursor_pointer()
        .on_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
            let double_click = matches!(
                event,
                ClickEvent::Mouse(mouse) if mouse.down.click_count >= 2
            );
            actions::select_by_id(this, id, cx);
            if double_click {
                actions::paste_and_close(this, cx);
            }
        }));

    if model.selected {
        card = card.border_color(rgba(ACCENT_BORDER)).shadow(vec![
            BoxShadow::new(px(0.), px(4.), ink(0x168CF040))
                .blur_radius(px(14.))
                .spread_radius(px(-4.)),
        ]);
    } else {
        card = card
            .border_color(rgba(BORDER))
            .shadow(vec![
                BoxShadow::new(px(0.), px(3.), ink(0x3C30201A))
                    .blur_radius(px(10.))
                    .spread_radius(px(-6.)),
            ])
            .hover(|style| {
                style.border_color(rgba(BORDER_STRONG)).shadow(vec![
                    BoxShadow::new(px(0.), px(5.), ink(0x3C302026))
                        .blur_radius(px(14.))
                        .spread_radius(px(-6.)),
                ])
            });
    }

    let header = div()
        .relative()
        .h(px(50.))
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .rounded_tl(px(CARD_RADIUS - 2.))
        .rounded_tr(px(CARD_RADIUS - 2.))
        .bg(gradient(135., palette.from, palette.to))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(0.))
                .px(px(12.))
                .pt(px(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgba(0xFFFFFFFF))
                                .line_height(px(20.))
                                .child(model.kind.label()),
                        )
                        .when(model.pinned, |this| {
                            this.child(icon(IconName::Star, 12.).text_color(rgba(0xFFFFFFFF)))
                        }),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(rgba(0xFFFFFFD9))
                        .line_height(px(14.))
                        .child(model.age.clone()),
                ),
        )
        .child(
            div()
                .absolute()
                .right(px(0.))
                .top(px(0.))
                .w(px(54.))
                .h(px(50.))
                .rounded_bl(px(17.))
                .rounded_tr(px(CARD_RADIUS - 2.))
                .bg(rgba(0xFFFFFF33))
                .border_l_1()
                .border_color(rgba(0xFFFFFF26))
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgba(0xFFFFFFFF))
                .child(icon(kind_icon(model.kind), 22.)),
        );

    card = card.child(header);

    match model.kind {
        ClipKind::Image => {
            let mut body = div()
                .relative()
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .overflow_hidden()
                .bg(rgba(CARD_BODY))
                .flex()
                .items_center()
                .justify_center();
            if let Some(thumb) = &model.thumb {
                body = body.child(
                    img(ImageSource::Render(thumb.image.clone()))
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                );
            } else {
                body = body.child(icon(IconName::Image, 42.).text_color(rgba(TEXT_FAINT)));
            }
            if let Some(detail) = &model.detail {
                body = body.child(
                    div()
                        .absolute()
                        .bottom(px(8.))
                        .left(px(0.))
                        .right(px(0.))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .h(px(22.))
                                .px(px(8.))
                                .rounded_full()
                                .bg(rgba(0x1E1A1480))
                                .flex()
                                .items_center()
                                .text_size(px(10.))
                                .text_color(rgba(0xFFFFFFFF))
                                .child(detail.clone()),
                        ),
                );
            }
            card = card.child(body);
        }
        ClipKind::Link => {
            let (domain, path) = split_link(&model.preview);
            let body = div()
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .overflow_hidden()
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(6.))
                .px(px(12.))
                .bg(gradient(158., tint(palette.from, 0x26), CARD_BODY))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(
                            div()
                                .size(px(34.))
                                .rounded(px(10.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(gradient(135., palette.from, palette.to))
                                .text_color(rgba(0xFFFFFFFF))
                                .child(icon(IconName::Globe, 18.)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_size(px(16.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .line_height(px(20.))
                                        .text_color(rgba(TEXT_PRIMARY))
                                        .truncate()
                                        .child(domain.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .line_height(px(13.))
                                        .text_color(rgba(TEXT_MUTED))
                                        .truncate()
                                        .child(if path.is_empty() {
                                            "网页链接".to_string()
                                        } else {
                                            path
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .child(
                            div()
                                .h(px(7.))
                                .w_full()
                                .rounded_full()
                                .bg(rgba(tint(palette.from, 0x4A))),
                        )
                        .child(
                            div()
                                .h(px(7.))
                                .w(px(160.))
                                .rounded_full()
                                .bg(rgba(tint(palette.from, 0x33))),
                        )
                        .child(
                            div()
                                .h(px(7.))
                                .w(px(112.))
                                .rounded_full()
                                .bg(rgba(tint(palette.from, 0x24))),
                        ),
                );

            let footer = div()
                .h(px(44.))
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .px(px(12.))
                .gap(px(8.))
                .border_t_1()
                .border_color(rgba(BORDER_SOFT))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.))
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(15.))
                                .text_color(rgba(TEXT_PRIMARY))
                                .truncate()
                                .child(domain),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .line_height(px(13.))
                                .text_color(rgba(TEXT_MUTED))
                                .truncate()
                                .child(model.preview.clone()),
                        ),
                );
            card = card.child(body).child(footer);
        }
        ClipKind::Text | ClipKind::RichText => {
            let body = div()
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .overflow_hidden()
                .bg(rgba(CARD_BODY))
                .px(px(12.))
                .pt(px(10.))
                .text_size(px(12.5))
                .line_height(px(18.))
                .font_weight(FontWeight::NORMAL)
                .text_color(rgba(TEXT_PRIMARY))
                .child(model.preview.clone());
            let footer = div()
                .h(px(30.))
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .px(px(12.))
                .text_size(px(10.5))
                .text_color(rgba(TEXT_MUTED))
                .child(model.detail.clone().unwrap_or_default());
            card = card.child(body).child(footer);
        }
    }

    card
}
