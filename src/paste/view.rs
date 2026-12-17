//! 剪贴板窗口的布局编排。这里只决定「放什么、放哪里」，
//! 不包含卡片/搜索框/空状态的具体样式，那些在 `components/` 里。

use std::time::Duration;

use gpui_kit::component::animation::cubic_bezier;
use gpui_kit::{
    Animation, AnimationExt as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, Window, div, px, rgba,
};

use super::PasteRoot;
use super::actions::{self, NextCategory, PreviousCategory};
use super::components::clip_card::{self, CardModel};
use super::components::{empty_state, footer, header, toast};
use super::layout::{
    CARD_GAP, COMPACT_BELOW_WIDTH, CONTENT_HEIGHT, CONTENT_PADDING_X, CONTENT_PADDING_Y,
    PANEL_RADIUS,
};
use super::model::{ClipKind, Filter, PasteState, current_time_ms, format_age, kind_of};
use crate::ui::theme::*;

struct ViewSnapshot {
    query: String,
    filter: Filter,
    total_items: usize,
    visible_len: usize,
    position: Option<usize>,
    cards: Vec<CardModel>,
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
        cards.push(CardModel {
            id: item.id,
            variant: ordinal as u64,
            preview,
            kind,
            pinned: item.pinned,
            age: format_age(item.ts, now).into(),
            detail,
            thumb,
            selected: ordinal == paste.selected,
        });
    }

    ViewSnapshot {
        query: paste.query.clone(),
        filter: paste.filter,
        total_items: paste.items.len(),
        visible_len: visible.len(),
        position: (!visible.is_empty()).then_some(paste.selected + 1),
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
    let compact = window.viewport_size().width < px(COMPACT_BELOW_WIDTH);

    let header = header::render(
        root,
        window,
        cx,
        header::HeaderProps {
            filter: snap.filter,
            query: &snap.query,
        },
    );

    let content = if snap.cards.is_empty() {
        div()
            .w_full()
            .h(px(CONTENT_HEIGHT))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .child(empty_state::render(
                root,
                window,
                cx,
                &snap.query,
                snap.filter,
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
            .items_center()
            .gap(px(CARD_GAP))
            .overflow_x_scroll()
            .track_scroll(&root.scroll);
        for card in &snap.cards {
            rail = rail.child(clip_card::render(card, cx));
        }

        div()
            .w_full()
            .h(px(CONTENT_HEIGHT))
            .flex_shrink_0()
            .flex()
            .flex_row()
            .items_center()
            .px(px(CONTENT_PADDING_X))
            .py(px(CONTENT_PADDING_Y))
            .child(rail)
    };

    let footer = footer::render(
        snap.position.map(|position| (position, snap.visible_len)),
        compact,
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
        .child(content)
        .child(footer);

    if let Some(current) = &root.toast {
        panel = panel.child(toast::render(current));
    }

    div()
        .size_full()
        .flex()
        .flex_col()
        .track_focus(&root.focus_handle)
        .child(panel)
        .key_context("PastePanel")
        .on_action(
            cx.listener(|this: &mut PasteRoot, _: &PreviousCategory, _window, cx| {
                actions::cycle_filter(this, false, cx);
            }),
        )
        .on_action(
            cx.listener(|this: &mut PasteRoot, _: &NextCategory, _window, cx| {
                actions::cycle_filter(this, true, cx);
            }),
        )
        .capture_key_down(cx.listener(actions::handle_key_down))
        .with_animation(
            "clipboard-panel-in",
            Animation::new(Duration::from_millis(190))
                .with_easing(cubic_bezier(0.16, 1.0, 0.3, 1.0)),
            move |element, delta| {
                element
                    .opacity(delta)
                    .relative()
                    .top(px(18. * (1. - delta)))
            },
        )
}
