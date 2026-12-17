use gpui_kit::assets::IconName;
use gpui_kit::prelude::StyledImage as _;
use gpui_kit::{
    BoxShadow, ClickEvent, Context, FontWeight, ImageSource, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div,
    img, px, rgba,
};

use super::super::PasteRoot;
use super::super::actions;
use super::super::layout::{CARD_HEIGHT, CARD_WIDTH};
use super::super::model::ClipKind;
use super::super::thumbs::Thumb;
use crate::ui::theme::*;
use crate::ui::widgets::*;

pub struct CardModel {
    pub id: i64,
    pub preview: SharedString,
    pub kind: ClipKind,
    pub pinned: bool,
    pub age: SharedString,
    pub detail: Option<SharedString>,
    pub thumb: Option<Thumb>,
    pub ordinal: Option<usize>,
    pub selected: bool,
}

fn kind_icon(kind: ClipKind) -> IconName {
    match kind {
        ClipKind::Text => IconName::Type,
        ClipKind::RichText => IconName::FileText,
        ClipKind::Link => IconName::Link,
        ClipKind::Image => IconName::Image,
    }
}

/// 一条横向 Paste 卡片：类型色、预览、相对时间、置顶星标和 Ctrl+数字 序号。
pub fn render(model: &CardModel, cx: &mut Context<PasteRoot>) -> impl IntoElement + use<> {
    let palette = kind_palette(model.kind);
    let id = model.id;

    let mut card = div()
        .id(SharedString::from(format!("clip-card-{id}")))
        .relative()
        .w(px(CARD_WIDTH))
        .h(px(CARD_HEIGHT))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(10.))
        .rounded(px(14.))
        .overflow_hidden()
        .border_1()
        .bg(gradient(
            155.,
            if model.selected {
                palette.selected_from
            } else {
                palette.card_from
            },
            if model.selected {
                palette.selected_to
            } else {
                palette.card_to
            },
        ))
        .text_color(rgba(TEXT_PRIMARY))
        .cursor_pointer()
        .on_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
            let double_click = matches!(
                event,
                ClickEvent::Mouse(mouse) if mouse.down.click_count >= 2
            );
            // 单击只预览，双击才粘贴，避免误触覆盖目标窗口焦点。
            actions::select_by_id(this, id, cx);
            if double_click {
                actions::paste_and_close(this, cx);
            }
        }));

    if model.selected {
        card = card
            .top(px(-1.))
            .border_color(rgba(ACCENT_BORDER))
            .shadow(vec![
                BoxShadow::new(px(0.), px(8.), ink(ACCENT_GLOW))
                    .blur_radius(px(24.))
                    .spread_radius(px(-6.)),
                BoxShadow::new(px(0.), px(2.), ink(0x00000066)).blur_radius(px(8.)),
            ]);
    } else {
        card = card
            .border_color(rgba(BORDER))
            .opacity(0.94)
            .shadow(vec![
                BoxShadow::new(px(0.), px(6.), ink(0x00000040))
                    .blur_radius(px(18.))
                    .spread_radius(px(-8.)),
            ])
            .hover(|style| {
                style
                    .opacity(1.)
                    .border_color(rgba(0xFFFFFF3D))
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(8.), ink(0x00000055))
                            .blur_radius(px(22.))
                            .spread_radius(px(-8.)),
                    ])
            });
    }

    let mut right = div().flex().items_center().gap(px(4.));
    if model.pinned {
        right = right.child(icon(IconName::Star, 12.).text_color(rgba(AMBER)));
    }
    if let Some(ordinal) = model.ordinal {
        right = right.child(
            div()
                .h(px(18.))
                .min_w(px(18.))
                .px(px(3.))
                .rounded(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(if model.selected {
                    ACCENT_SOFT
                } else {
                    KEYCAP_BG
                }))
                .border_1()
                .border_color(rgba(if model.selected {
                    0x9B8EFF4A
                } else {
                    KEYCAP_BORDER
                }))
                .text_size(px(9.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgba(if model.selected {
                    ACCENT_LIGHT
                } else {
                    TEXT_SECONDARY
                }))
                .child(ordinal.to_string()),
        );
    }

    let top = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(5.))
        .child(
            div()
                .h(px(20.))
                .px(px(6.))
                .rounded(px(5.))
                .flex()
                .items_center()
                .gap(px(4.))
                .flex_shrink_0()
                .bg(rgba(palette.soft))
                .text_color(rgba(palette.accent))
                .text_size(px(10.))
                .font_weight(FontWeight::MEDIUM)
                .child(icon(kind_icon(model.kind), 12.))
                .child(model.kind.label()),
        )
        .child(right);

    let bottom = {
        let mut row = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(icon(IconName::Clock3, 10.).text_color(rgba(TEXT_FAINT)))
            .child(
                div()
                    .text_size(px(10.))
                    .text_color(rgba(TEXT_FAINT))
                    .line_height(px(11.))
                    .child(model.age.clone()),
            )
            .child(div().flex_1());
        if let Some(detail) = &model.detail {
            row = row.child(
                div()
                    .text_size(px(9.5))
                    .text_color(rgba(TEXT_FAINT))
                    .line_height(px(11.))
                    .child(detail.clone()),
            );
        }
        row
    };

    card = card.child(top);

    if model.kind == ClipKind::Image {
        let mut well = div()
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .rounded(px(9.))
            .overflow_hidden()
            .bg(rgba(IMAGE_WELL))
            .flex()
            .items_center()
            .justify_center();
        if let Some(thumb) = &model.thumb {
            well = well.child(
                img(ImageSource::Render(thumb.image.clone()))
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            );
        } else {
            well = well
                .child(icon(IconName::Image, 24.).text_color(rgba(palette.accent).opacity(0.72)));
        }
        card = card.child(well);
    } else {
        card = card.child(
            div()
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .overflow_hidden()
                .text_size(px(12.5))
                .line_height(px(18.))
                .font_weight(FontWeight::NORMAL)
                .text_color(if model.kind == ClipKind::Link {
                    rgba(palette.accent)
                } else {
                    rgba(TEXT_PRIMARY)
                })
                .child(model.preview.clone()),
        );
    }

    card = card.child(bottom);

    if model.selected {
        // 顶部细亮线让选中卡在不加粗描边（不引起布局抖动）的情况下更醒目。
        card = card.child(
            div()
                .absolute()
                .top(px(0.))
                .left(px(20.))
                .right(px(20.))
                .h(px(2.))
                .rounded_full()
                .bg(rgba(palette.accent)),
        );
    }

    card
}
