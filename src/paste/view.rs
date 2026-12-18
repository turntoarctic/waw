//! 剪贴板窗口的布局编排。这里只决定「放什么、放哪里」，
//! 不包含卡片/搜索框/空状态的具体样式，那些在 `components/` 里。

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::Duration;

use gpui_kit::component::animation::cubic_bezier;
use gpui_kit::{
    Animation, AnimationExt as _, Context, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px, rgba,
};

use super::PasteRoot;
use super::actions::{self, NextCategory, PreviousCategory};
use super::components::clip_card::{self, CardModel};
use super::components::{card_menu, color_picker, empty_state, header, toast};
use super::layout::{
    CARD_GAP, CONTENT_BOTTOM_PADDING, CONTENT_PADDING_X, CONTENT_TOP_PADDING, PANEL_RADIUS,
};
use super::model::{ClipKind, Filter, PasteState, current_time_ms, format_age, kind_of};
use crate::store::ClipCategory;
use crate::ui::theme::*;

struct ViewSnapshot {
    query: String,
    filter: Filter,
    categories: Vec<ClipCategory>,
    active_category: Option<i64>,
    total_items: usize,
    cards: Vec<CardModel>,
}

fn content_animation_key(snap: &ViewSnapshot) -> u64 {
    let mut hasher = DefaultHasher::new();
    snap.filter.label().hash(&mut hasher);
    snap.active_category.hash(&mut hasher);
    snap.query.hash(&mut hasher);
    for card in &snap.cards {
        card.id.hash(&mut hasher);
        card.pinned.hash(&mut hasher);
    }
    hasher.finish()
}

fn header_animation_key(snap: &ViewSnapshot, search_active: bool) -> u64 {
    let mut hasher = DefaultHasher::new();
    snap.filter.label().hash(&mut hasher);
    snap.active_category.hash(&mut hasher);
    search_active.hash(&mut hasher);
    for category in &snap.categories {
        category.id.hash(&mut hasher);
        category.name.hash(&mut hasher);
        category.color.hash(&mut hasher);
    }
    hasher.finish()
}

fn snapshot(root: &PasteRoot) -> ViewSnapshot {
    let now = current_time_ms();
    let mut shared = root.overlay.lock().unwrap();
    let paste: &mut PasteState = &mut shared.paste;
    let visible = paste.visible();

    if visible.is_empty() {
        paste.selected = 0;
    } else if paste.selected >= visible.len() {
        paste.selected = visible.len() - 1;
    }

    let mut cards = Vec::with_capacity(visible.len());
    for (ordinal, &absolute) in visible.iter().enumerate() {
        let item = &paste.items[absolute];
        let kind = kind_of(item);
        let preview = paste.preview_of(item);
        let char_count = preview.chars().count();
        let thumb = if kind == ClipKind::Image {
            paste.thumbs.ensure(item)
        } else {
            None
        };
        let detail = match kind {
            ClipKind::Image => thumb
                .as_ref()
                .map(|thumb| format!("{}×{}", thumb.width, thumb.height))
                .map(Into::into),
            ClipKind::Text | ClipKind::RichText => Some(format!("{char_count} 字符").into()),
            ClipKind::Link => None,
        };
        let age = match item.source_app.as_deref() {
            Some(source) => format!("{} · {source}", format_age(item.ts, now)),
            None => format_age(item.ts, now),
        };
        cards.push(CardModel {
            id: item.id,
            variant: ordinal as u64,
            preview,
            kind,
            pinned: item.pinned,
            age: age.into(),
            detail,
            thumb,
            selected: ordinal == paste.selected,
        });
    }

    ViewSnapshot {
        query: paste.query.clone(),
        filter: paste.filter,
        categories: paste.categories.clone(),
        active_category: paste.active_category,
        total_items: paste.items.len(),
        cards,
    }
}

/// 每帧从共享状态取一份只读快照，随后释放锁，再把快照交给各组件。
pub fn render(
    root: &mut PasteRoot,
    window: &mut Window,
    cx: &mut Context<PasteRoot>,
) -> impl IntoElement {
    let snap = snapshot(root);

    let header = header::render(
        root,
        window,
        cx,
        header::HeaderProps {
            filter: snap.filter,
            query: &snap.query,
            categories: &snap.categories,
            active_category: snap.active_category,
        },
    );
    let search_active = root.search.focus_handle(cx).is_focused(window) || !snap.query.is_empty();
    let header = header.with_animation(
        gpui_kit::SharedString::from(format!(
            "clipboard-header-{}",
            header_animation_key(&snap, search_active)
        )),
        Animation::new(Duration::from_millis(170)).with_easing(cubic_bezier(0.22, 1.0, 0.36, 1.0)),
        |element, delta| element.opacity(delta),
    );

    let content = if snap.cards.is_empty() {
        div()
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(empty_state::render(
                root,
                window,
                cx,
                &snap.query,
                snap.filter,
                snap.active_category,
                snap.total_items,
            ))
    } else {
        let mut rail = div()
            .id("clip-cards")
            .h_full()
            .min_w(px(0.))
            .flex_1()
            .flex()
            .flex_row()
            .items_start()
            .gap(px(CARD_GAP))
            .overflow_x_scroll()
            .track_scroll(&root.scroll);
        for card in &snap.cards {
            rail = rail.child(clip_card::render(card, cx));
        }

        div()
            .w_full()
            .flex_1()
            .min_h(px(0.))
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_start()
            .px(px(CONTENT_PADDING_X))
            .pt(px(CONTENT_TOP_PADDING))
            .pb(px(CONTENT_BOTTOM_PADDING))
            .child(rail)
    };

    let content = content.with_animation(
        gpui_kit::SharedString::from(format!(
            "clipboard-content-{}",
            content_animation_key(&snap)
        )),
        Animation::new(Duration::from_millis(160)).with_easing(cubic_bezier(0.22, 1.0, 0.36, 1.0)),
        |element, delta| element.opacity(delta).relative().top(px(5. * (1. - delta))),
    );

    let mut panel = div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .rounded(px(PANEL_RADIUS))
        .overflow_hidden()
        .border_1()
        .border_color(rgba(PANEL_BORDER))
        .bg(rgba(PANEL))
        .child(header)
        .child(content);

    if let Some(current) = &root.toast {
        let epoch = root.toast_epoch;
        panel = panel.child(toast::render(current, epoch));
    }

    let mut shell = div()
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .track_focus(&root.focus_handle)
        .child(panel);
    let viewport = window.viewport_size();
    if let Some(menu) = root.card_menu {
        shell = shell.child(
            card_menu::render(root, viewport.width.as_f32(), viewport.height.as_f32(), cx)
                .with_animation(
                    gpui_kit::SharedString::from(format!(
                        "clipboard-card-menu-{}-{}-{}-{}",
                        menu.item_id,
                        menu.show_move,
                        menu.x.to_bits(),
                        menu.y.to_bits()
                    )),
                    Animation::new(Duration::from_millis(140))
                        .with_easing(cubic_bezier(0.22, 1.0, 0.36, 1.0)),
                    |element, delta| element.opacity(delta),
                ),
        );
    }
    if let Some(picker) = root.color_picker {
        let picker_category_id = picker.category_id;
        let selected = {
            let shared = root.overlay.lock().unwrap();
            shared
                .paste
                .categories
                .iter()
                .find(|category| category.id == picker.category_id)
                .map(|category| category.color)
                .unwrap_or(0)
        };
        shell = shell.child(
            color_picker::render(
                selected,
                picker,
                "header-color-option",
                (viewport.width.as_f32(), viewport.height.as_f32()),
                cx,
                move |this, color, window, cx| {
                    actions::set_category_color(this, picker_category_id, color, window, cx);
                },
                |this, window, cx| {
                    actions::close_color_picker(this, window, cx);
                },
            )
            .with_animation(
                gpui_kit::SharedString::from(format!(
                    "clipboard-header-color-picker-{}-{}-{}",
                    picker.category_id,
                    picker.x.to_bits(),
                    picker.y.to_bits()
                )),
                Animation::new(Duration::from_millis(140))
                    .with_easing(cubic_bezier(0.22, 1.0, 0.36, 1.0)),
                |element, delta| element.opacity(delta),
            ),
        );
    }
    shell
        .key_context("PastePanel")
        .on_action(
            cx.listener(|this: &mut PasteRoot, _: &PreviousCategory, window, cx| {
                if this.search.focus_handle(cx).is_focused(window) {
                    actions::cycle_filter(this, false, cx);
                    cx.stop_propagation();
                }
            }),
        )
        .on_action(
            cx.listener(|this: &mut PasteRoot, _: &NextCategory, window, cx| {
                if this.search.focus_handle(cx).is_focused(window) {
                    actions::cycle_filter(this, true, cx);
                    cx.stop_propagation();
                }
            }),
        )
        .capture_key_down(cx.listener(actions::handle_key_down))
        .with_animation(
            "clipboard-panel-in",
            Animation::new(Duration::from_millis(220))
                .with_easing(cubic_bezier(0.16, 1.0, 0.3, 1.0)),
            move |element, delta| {
                element
                    .opacity(delta)
                    .relative()
                    .top(px(18. * (1. - delta)))
            },
        )
}
