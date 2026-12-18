//! 卡片右键菜单：查看详情，或选择目标分类来完成移动。

use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    BoxShadow, Context, Div, ElementId, FontWeight, InteractiveElement as _, ParentElement as _,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div, px, rgba,
};

use super::super::{PasteRoot, actions};
use crate::ui::theme::*;
use crate::ui::widgets::icon;

fn menu_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_name: Option<IconName>,
    active: bool,
) -> Stateful<Div> {
    let mut row = div()
        .id(id)
        .h(px(32.))
        .px(px(9.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(7.))
        .cursor_pointer()
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgba(TEXT_PRIMARY))
        .hover(|style| style.bg(rgba(HOVER)));
    if active {
        row = row.bg(rgba(ACCENT_SOFT));
    }
    if let Some(icon_name) = icon_name {
        row = row.child(icon(icon_name, 14.).text_color(rgba(TEXT_SECONDARY)));
    }
    row.child(div().flex_1().min_w(px(0.)).truncate().child(label.into()))
}

fn danger_menu_row(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    icon_name: Option<IconName>,
) -> Stateful<Div> {
    let mut row = div()
        .id(id)
        .h(px(32.))
        .px(px(9.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .gap(px(7.))
        .cursor_pointer()
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgba(DANGER))
        .hover(|style| style.bg(rgba(DANGER_BG)));
    if let Some(icon_name) = icon_name {
        row = row.child(icon(icon_name, 14.).text_color(rgba(DANGER)));
    }
    row.child(div().flex_1().min_w(px(0.)).truncate().child(label.into()))
}

pub fn render(
    root: &PasteRoot,
    viewport_width: f32,
    viewport_height: f32,
    cx: &mut Context<PasteRoot>,
) -> Stateful<Div> {
    let Some(menu) = root.card_menu else {
        return div().id("card-menu-empty");
    };
    let (preview, categories, active_category) = {
        let shared = root.overlay.lock().unwrap();
        let paste = &shared.paste;
        let preview = paste
            .items
            .iter()
            .find(|item| item.id == menu.item_id)
            .map(|item| paste.preview_of(item))
            .unwrap_or_default();
        (preview, paste.categories.clone(), paste.active_category)
    };

    let width = if menu.show_move { 228. } else { 196. };
    let max_height = (viewport_height - 16.).max(140.);
    let estimated_height = if menu.show_move {
        34. + (categories.len() as f32 + 1.) * 32. + 14.
    } else {
        34. + 102. + 12.
    };
    let height = estimated_height.min(max_height);
    let x = menu.x.min((viewport_width - width - 8.).max(8.)).max(8.);
    let y = menu.y.min((viewport_height - height - 8.).max(8.)).max(8.);

    let mut menu_box = div()
        .id("card-menu")
        .occlude()
        .absolute()
        .left(px(x))
        .top(px(y))
        .w(px(width))
        .max_h(px(max_height))
        .rounded(px(16.))
        .overflow_hidden()
        .flex()
        .flex_col()
        .bg(rgba(CARD_BODY))
        .border_1()
        .border_color(rgba(BORDER_STRONG))
        .shadow(vec![
            BoxShadow::new(px(0.), px(10.), ink(0x2B26203D))
                .blur_radius(px(24.))
                .spread_radius(px(-6.)),
            BoxShadow::new(px(0.), px(2.), ink(0x2B262024)).blur_radius(px(8.)),
        ])
        .on_mouse_down_out(
            cx.listener(|this, _ev: &gpui_kit::MouseDownEvent, _window, cx| {
                actions::close_card_menu(this, cx);
            }),
        )
        .child(
            div()
                .px(px(10.))
                .pt(px(8.))
                .pb(px(5.))
                .text_size(px(10.))
                .text_color(rgba(TEXT_MUTED))
                .truncate()
                .child(preview),
        );

    if menu.show_move {
        let list_max_height = (max_height - 80.).max(72.);
        menu_box = menu_box.child(
            div()
                .px(px(6.))
                .pt(px(4.))
                .pb(px(2.))
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(10.))
                .text_color(rgba(TEXT_MUTED))
                .child(format!("移动到分类 · {} 个", categories.len() + 1))
                .when(categories.len() > 5, |this| this.child("滚动查看更多")),
        );
        menu_box = menu_box.child(
            div().px(px(4.)).pb(px(4.)).child(
                menu_row(
                    "card-menu-to-clipboard",
                    "剪贴板",
                    Some(IconName::Clipboard),
                    active_category.is_none(),
                )
                .on_click(cx.listener(move |this, _ev, _window, cx| {
                    actions::move_item_to_category(this, menu.item_id, None, cx);
                })),
            ),
        );
        menu_box = menu_box.child(div().mx(px(8.)).h(px(1.)).bg(rgba(BORDER_SOFT)));
        let mut list = div()
            .id("card-menu-move-list")
            .flex()
            .flex_col()
            .gap(px(2.))
            .overflow_y_scroll()
            .track_scroll(&root.menu_scroll)
            .max_h(px(list_max_height))
            .px(px(4.))
            .pt(px(3.))
            .pb(px(6.));
        if categories.is_empty() {
            list = list.child(
                div()
                    .px(px(6.))
                    .py(px(8.))
                    .text_size(px(10.5))
                    .text_color(rgba(TEXT_MUTED))
                    .child("还没有自定义分类，使用顶部 + 新建"),
            );
        }
        for category in &categories {
            let category_id = category.id;
            let current = active_category == Some(category_id);
            let mut row = div()
                .id(SharedString::from(format!("card-menu-to-{category_id}")))
                .h(px(32.))
                .px(px(9.))
                .rounded(px(8.))
                .flex()
                .items_center()
                .gap(px(7.))
                .cursor_pointer()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgba(TEXT_PRIMARY))
                .hover(|style| style.bg(rgba(HOVER)))
                .child(
                    div()
                        .size(px(9.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(rgba(category_palette_color(category.color))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(0.))
                        .truncate()
                        .child(category.name.clone()),
                );
            if current {
                row = row.bg(rgba(ACCENT_SOFT)).child(
                    div()
                        .text_size(px(9.))
                        .text_color(rgba(ACCENT_LIGHT))
                        .child("当前"),
                );
            }
            list = list.child(row.on_click(cx.listener(move |this, _ev, _window, cx| {
                actions::move_item_to_category(this, menu.item_id, Some(category_id), cx);
            })));
        }
        menu_box = menu_box.child(list);
    } else {
        let mut list = div().flex().flex_col().gap(px(2.)).px(px(4.)).pb(px(6.));
        list = list
            .child(
                menu_row("card-menu-detail", "查看详情", Some(IconName::Eye), false).on_click(
                    cx.listener(move |this, _ev, _window, cx| {
                        actions::open_card_detail(this, menu.item_id, cx);
                    }),
                ),
            )
            .child(
                menu_row("card-menu-move", "移动", Some(IconName::MoveRight), false).on_click(
                    cx.listener(|this, _ev, _window, cx| {
                        actions::show_card_menu_move(this, cx);
                    }),
                ),
            )
            .child(
                danger_menu_row("card-menu-delete", "删除", Some(IconName::Trash)).on_click(
                    cx.listener(move |this, _ev, _window, cx| {
                        this.card_menu = None;
                        actions::delete_item(this, menu.item_id, cx);
                    }),
                ),
            );
        menu_box = menu_box.child(list);
    }
    menu_box
}
