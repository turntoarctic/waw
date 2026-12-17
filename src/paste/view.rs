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
    CARD_GAP, COMPACT_BELOW_WIDTH, CONTENT_HEIGHT, CONTENT_PADDING_X, PANEL_HEIGHT,
};
use super::model::{ClipKind, Filter, PasteState, current_time_ms, format_age, kind_of};
use crate::ui::theme::*;

struct ViewSnapshot {
    query: String,
    filter: Filter,
    counts: [(Filter, usize); 5],
    total_items: usize,
    has_more: bool,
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
        let thumb = if kind == ClipKind::Image {
            paste.thumbs.ensure(item)
        } else {
            None
        };
        let detail = if kind == ClipKind::Image {
            thumb
                .as_ref()
                .map(|thumb| format!("{}×{}", thumb.width, thumb.height))
                .map(Into::into)
        } else {
            None
        };
        cards.push(CardModel {
            id: item.id,
            preview,
            kind,
            pinned: item.pinned,
            age: format_age(item.ts, now).into(),
            detail,
            thumb,
            ordinal: (ordinal < 9).then_some(ordinal + 1),
            selected: ordinal == paste.selected,
        });
    }

    ViewSnapshot {
        query: paste.query.clone(),
        filter: paste.filter,
        counts: paste.counts(),
        total_items: paste.items.len(),
        has_more: paste.has_more,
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
            total_items: snap.total_items,
            has_more: snap.has_more,
            filter: snap.filter,
            counts: snap.counts,
            query: &snap.query,
            compact,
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
            .py(px(8.))
            .child(rail)
    };

    let footer = footer::render(
        snap.position.map(|position| (position, snap.visible_len)),
        compact,
    );

    let mut panel = div()
        .relative()
        .w_full()
        .h(px(PANEL_HEIGHT))
        .flex()
        .flex_col()
        .overflow_hidden()
        .border_1()
        .border_color(rgba(BORDER))
        .bg(rgba(PANEL));

    // 两团极淡的色光只负责让深色面板有层次，不承载信息，也不可交互。
    panel = panel
        .child(
            div()
                .absolute()
                .top(px(-180.))
                .left(px(-80.))
                .w(px(540.))
                .h(px(300.))
                .rounded_full()
                .bg(gradient(132., 0x8B7CFF28, 0x8B7CFF00)),
        )
        .child(
            div()
                .absolute()
                .bottom(px(-200.))
                .right(px(20.))
                .w(px(520.))
                .h(px(320.))
                .rounded_full()
                .bg(gradient(310., 0x5C8FFF22, 0x5C8FFF00)),
        )
        .child(header)
        .child(content)
        .child(footer);

    if let Some(current) = &root.toast {
        panel = panel.child(toast::render(current));
    }

    div()
        .size_full()
        .flex()
        .justify_center()
        .items_start()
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
            Animation::new(Duration::from_millis(180))
                .with_easing(cubic_bezier(0.16, 1.0, 0.3, 1.0)),
            move |element, delta| {
                element
                    .opacity(delta)
                    .relative()
                    .top(px(-14. * (1. - delta)))
            },
        )
}
