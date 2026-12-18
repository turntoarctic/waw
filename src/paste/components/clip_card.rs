use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::prelude::{FluentBuilder as _, StyledImage as _};
use gpui_kit::{
    Animation, AnimationExt as _, AppContext as _, BoxShadow, ClickEvent, Context, Div, FontWeight,
    ImageSource, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, img, px, rgba,
};

use super::super::PasteRoot;
use super::super::actions;
use super::super::layout::{CARD_HEIGHT, CARD_RADIUS, CARD_WIDTH};
use super::super::model::ClipKind;
use super::super::thumbs::Thumb;
use crate::ui::theme::*;
use crate::ui::widgets::*;

#[derive(Clone)]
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

/// Payload for dragging a clipboard card onto a category name.
#[derive(Clone)]
pub struct CardDrag {
    pub item_id: i64,
    pub model: CardModel,
}

struct CardDragPreview {
    model: CardModel,
    grab_x: f32,
    grab_y: f32,
}

impl Render for CardDragPreview {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        // 让整卡预览落在指针下方 12px：拖动到顶部分类标签时，
        // 标签本身仍露在卡片上方，能看到拖拽悬停高亮。
        div()
            .pl(px(self.grab_x))
            .pt(px(self.grab_y + 12.))
            .child(card_visual(&self.model))
    }
}

fn kind_icon(kind: ClipKind) -> IconName {
    match kind {
        ClipKind::Text => IconName::FileText,
        ClipKind::RichText => IconName::Layers,
        ClipKind::Link => IconName::Link,
        ClipKind::Image => IconName::Image,
        ClipKind::Color => IconName::Palette,
        ClipKind::Email => IconName::Mail,
        ClipKind::Phone => IconName::Phone,
        ClipKind::Path => IconName::Folder,
        ClipKind::Json => IconName::Braces,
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

/// 一条 Paste 风格卡片的纯视觉部分；真实卡片和拖动预览共用同一份内容。
fn card_visual(model: &CardModel) -> Div {
    let palette = kind_palette(model.kind, model.variant);

    let mut card = div()
        .relative()
        .w(px(CARD_WIDTH))
        .h(px(CARD_HEIGHT))
        .flex_grow_0()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .rounded(px(CARD_RADIUS))
        .overflow_hidden()
        .border_2()
        .bg(rgba(CARD_BODY))
        .text_color(rgba(TEXT_PRIMARY));

    if model.selected {
        // 选中态：3px 蓝色描边 + 外发光，卡片外框尺寸保持不变。
        card = card.border_3().border_color(rgba(ACCENT)).shadow(vec![
            BoxShadow::new(px(0.), px(0.), ink(ACCENT_GLOW))
                .blur_radius(px(18.))
                .spread_radius(px(3.)),
        ]);
    } else {
        card = card
            .border_color(rgba(BORDER))
            .hover(|style| style.border_color(rgba(BORDER_STRONG)));
    }

    let header = div()
        .relative()
        .h(px(44.))
        .w_full()
        .flex_shrink_0()
        .overflow_hidden()
        .rounded_tl(px(CARD_RADIUS - 2.))
        .rounded_tr(px(CARD_RADIUS - 2.))
        .bg(gradient(135., palette.from, palette.to))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(0.))
                .pl(px(10.))
                .pr(px(46.))
                .pt(px(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgba(0xFFFFFFFF))
                                .line_height(px(19.))
                                .child(model.kind.label()),
                        )
                        .when(model.pinned, |this| {
                            this.child(icon(IconName::Star, 12.).text_color(rgba(0xFFFFFFFF)))
                        }),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(rgba(0xFFFFFFD9))
                        .line_height(px(13.))
                        .truncate()
                        .child(model.age.clone()),
                ),
        )
        .child(
            div()
                .absolute()
                .right(px(0.))
                .top(px(0.))
                .w(px(46.))
                .h(px(44.))
                .rounded_bl(px(14.))
                .rounded_tr(px(CARD_RADIUS - 2.))
                .bg(rgba(0xFFFFFF33))
                .border_l_1()
                .border_color(rgba(0xFFFFFF26))
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgba(0xFFFFFFFF))
                .child(icon(kind_icon(model.kind), 19.)),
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
                .rounded_bl(px(CARD_RADIUS - 2.))
                .rounded_br(px(CARD_RADIUS - 2.))
                .bg(rgba(CARD_BODY))
                .flex()
                .items_center()
                .justify_center();
            if let Some(thumb) = &model.thumb {
                body = body.child(
                    img(ImageSource::Render(thumb.image.clone()))
                        .size_full()
                        .object_fit(ObjectFit::Cover)
                        .rounded_bl(px(CARD_RADIUS - 2.))
                        .rounded_br(px(CARD_RADIUS - 2.)),
                );
            } else {
                body = body.child(icon(IconName::Image, 42.).text_color(rgba(TEXT_FAINT)));
            }
            if let Some(detail) = &model.detail {
                body = body.child(
                    div()
                        .absolute()
                        .bottom(px(6.))
                        .left(px(0.))
                        .right(px(0.))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .h(px(20.))
                                .px(px(8.))
                                .rounded_full()
                                .bg(rgba(0x1E1A1480))
                                .flex()
                                .items_center()
                                .text_size(px(9.5))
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
                .gap(px(4.))
                .px(px(10.))
                .bg(gradient(158., tint(palette.from, 0x26), CARD_BODY))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .size(px(30.))
                                .rounded(px(9.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(gradient(135., palette.from, palette.to))
                                .text_color(rgba(0xFFFFFFFF))
                                .child(icon(IconName::Globe, 16.)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w(px(0.))
                                .child(
                                    div()
                                        .text_size(px(15.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .line_height(px(18.))
                                        .text_color(rgba(TEXT_PRIMARY))
                                        .truncate()
                                        .child(domain.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .line_height(px(12.))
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
                        .gap(px(3.))
                        .child(
                            div()
                                .h(px(6.))
                                .w_full()
                                .rounded_full()
                                .bg(rgba(tint(palette.from, 0x4A))),
                        )
                        .child(
                            div()
                                .h(px(6.))
                                .w(px(132.))
                                .rounded_full()
                                .bg(rgba(tint(palette.from, 0x33))),
                        )
                        .child(
                            div()
                                .h(px(6.))
                                .w(px(92.))
                                .rounded_full()
                                .bg(rgba(tint(palette.from, 0x24))),
                        ),
                );

            let footer = div()
                .h(px(38.))
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .px(px(10.))
                .gap(px(6.))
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
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(14.))
                                .text_color(rgba(TEXT_PRIMARY))
                                .truncate()
                                .child(domain),
                        )
                        .child(
                            div()
                                .text_size(px(9.5))
                                .line_height(px(12.))
                                .text_color(rgba(TEXT_MUTED))
                                .truncate()
                                .child(model.preview.clone()),
                        ),
                );
            card = card.child(body).child(footer);
        }
        ClipKind::Text
        | ClipKind::RichText
        | ClipKind::Color
        | ClipKind::Email
        | ClipKind::Phone
        | ClipKind::Path
        | ClipKind::Json => {
            let body = div()
                .w_full()
                .flex_1()
                .min_h(px(0.))
                .overflow_hidden()
                .bg(rgba(CARD_BODY))
                .px(px(10.))
                .pt(px(8.))
                .text_size(px(12.))
                .line_height(px(17.))
                .font_weight(FontWeight::NORMAL)
                .text_color(rgba(TEXT_PRIMARY))
                .child(model.preview.clone());
            let footer = div()
                .h(px(26.))
                .w_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(6.))
                .px(px(10.))
                .text_size(px(10.))
                .text_color(rgba(TEXT_MUTED))
                .child(model.detail.clone().unwrap_or_default());
            card = card.child(body).child(footer);
        }
    }

    card
}

/// 可交互的卡片：点击/双击、右键菜单，以及带完整卡片预览的拖拽。
pub fn render(model: &CardModel, cx: &mut Context<PasteRoot>) -> impl IntoElement + use<> {
    let id = model.id;
    let drag = CardDrag {
        item_id: id,
        model: model.clone(),
    };
    card_visual(model)
        .id(SharedString::from(format!("clip-card-{id}")))
        .cursor_pointer()
        .on_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
            let double_click = matches!(
                event,
                ClickEvent::Mouse(mouse) if mouse.down.click_count >= 2
            );
            actions::select_by_id(this, id, cx);
            if double_click {
                // 双击等同于点中该卡片后按 Enter：复制成功提示 / 关闭设置保持一致。
                actions::copy_selected(this, cx);
            }
        }))
        .on_aux_click(cx.listener(move |this, event: &ClickEvent, _window, cx| {
            actions::open_card_menu(this, id, event.position(), cx);
        }))
        .on_drag(drag, |drag: &CardDrag, position, _, cx| {
            let model = drag.model.clone();
            cx.new(|_| CardDragPreview {
                model,
                grab_x: position.x.as_f32(),
                grab_y: position.y.as_f32(),
            })
        })
        .with_animation(
            SharedString::from(format!(
                "clip-card-selection-{id}-{}-{}",
                model.variant, model.selected
            )),
            Animation::new(Duration::from_millis(190)),
            {
                let selected = model.selected;
                move |element, delta| {
                    if selected {
                        // 只脉冲蓝色光晕，不移动卡片位置：卡片轨道的高度正好是卡片高度，
                        // 如果上抬会越过滚动容器的顶部而被裁掉一小块。
                        let pulse = (std::f32::consts::PI * delta).sin();
                        element.shadow(vec![
                            BoxShadow::new(px(0.), px(0.), ink(ACCENT_GLOW))
                                .blur_radius(px(18. + 10. * pulse))
                                .spread_radius(px(3. + 2. * pulse)),
                        ])
                    } else {
                        element
                    }
                }
            },
        )
}
