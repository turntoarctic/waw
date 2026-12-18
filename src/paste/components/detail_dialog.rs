//! 卡片详情独立窗口：显示完整文本 / 图片及元信息。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::animation::cubic_bezier;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, BoxShadow, Context, FocusHandle, FontWeight,
    ImageSource, InteractiveElement as _, IntoElement, ObjectFit, ParentElement as _, Render,
    ScrollHandle, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Window,
    WindowControlArea, div, img, px, rgba,
};

use crate::overlay::Overlay;
use crate::paste::model::{ClipKind, current_time_ms, format_age, kind_of};
use crate::ui::theme::*;
use crate::ui::widgets::icon;

/// 独立的顶层详情窗口；不占用剪贴板面板内部空间。
pub struct DetailWindow {
    overlay: Arc<Mutex<Overlay>>,
    item_id: i64,
    focus_handle: FocusHandle,
    scroll: ScrollHandle,
}

impl DetailWindow {
    pub fn new(
        overlay: Arc<Mutex<Overlay>>,
        item_id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        crate::acrylic::apply(window);
        crate::window_shape::apply_rounded(window, 16.);
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        Self {
            overlay,
            item_id,
            focus_handle,
            scroll: ScrollHandle::new(),
        }
    }
}

impl Render for DetailWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let viewport_width = viewport.width.as_f32();
        let viewport_height = viewport.height.as_f32();

        let found = {
            let mut shared = self.overlay.lock().unwrap();
            let paste = &mut shared.paste;
            paste
                .items
                .iter()
                .find(|item| item.id == self.item_id)
                .cloned()
                .map(|item| {
                    let preview = paste.preview_of(&item).to_string();
                    let kind = kind_of(&item);
                    let thumb = if kind == ClipKind::Image {
                        paste.thumbs.ensure(&item)
                    } else {
                        None
                    };
                    (item, kind, preview, thumb)
                })
        };

        let (meta, body): (String, AnyElement) = if let Some((item, kind, preview, thumb)) = found {
            let detail = match kind {
                ClipKind::Image => thumb
                    .as_ref()
                    .map(|thumb| format!("{} × {}", thumb.width, thumb.height))
                    .unwrap_or_else(|| "图片".to_string()),
                _ => format!("{} 字符", preview.chars().count()),
            };
            let source = item
                .source_app
                .as_deref()
                .map(|app| format!(" · 来自 {app}"))
                .unwrap_or_default();
            let meta = format!(
                "{} · {} · {}{}{}",
                kind.label(),
                format_age(item.ts, current_time_ms()),
                detail,
                if item.pinned { " · 已置顶" } else { "" },
                source
            );
            let body = if let Some(thumb) = thumb {
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(12.))
                    .overflow_hidden()
                    .bg(rgba(0xFFFFFF12))
                    .child(
                        img(ImageSource::Render(thumb.image.clone()))
                            .max_w(px((viewport_width - 28.).max(120.)))
                            .max_h(px((viewport_height - 150.).max(80.)))
                            .object_fit(ObjectFit::Contain),
                    )
                    .into_any_element()
            } else {
                div()
                    .id("card-detail-scroll")
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(
                        div()
                            .w_full()
                            .pr(px(6.))
                            .text_size(px(14.))
                            .line_height(px(23.))
                            .text_color(rgba(TEXT_PRIMARY))
                            .child(SelectableText::new("card-detail-text", preview)),
                    )
                    .into_any_element()
            };
            (meta, body)
        } else {
            (
                "条目已不存在".to_string(),
                div()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(rgba(TEXT_MUTED))
                    .child("这个条目可能已被删除")
                    .into_any_element(),
            )
        };

        div()
            .id("card-detail-window")
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.))
            .p(px(14.))
            .rounded(px(16.))
            .overflow_hidden()
            .bg(rgba(WINDOW_SURFACE))
            .border_1()
            .border_color(rgba(BORDER_STRONG))
            .text_color(rgba(TEXT_PRIMARY))
            .shadow(vec![
                BoxShadow::new(px(0.), px(14.), ink(0x15162C66))
                    .blur_radius(px(32.))
                    .spread_radius(px(-8.)),
            ])
            .track_focus(&self.focus_handle)
            .capture_key_down(
                cx.listener(|_this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    if ev.keystroke.key == "escape" {
                        window.remove_window();
                        cx.stop_propagation();
                    }
                }),
            )
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(0.))
                            .h_full()
                            .flex()
                            .items_center()
                            .window_control_area(WindowControlArea::Drag)
                            .text_size(px(15.))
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
                            .on_click(cx.listener(|_this, _ev, window, _cx| {
                                window.remove_window();
                            })),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .text_size(px(10.5))
                    .text_color(rgba(TEXT_MUTED))
                    .child(meta),
            )
            .child(body)
            .child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .text_size(px(9.5))
                    .text_color(rgba(TEXT_MUTED))
                    .child("拖动标题栏移动 · 按 Esc 或点击右上角关闭"),
            )
            .with_animation(
                "clipboard-detail-window-in",
                Animation::new(Duration::from_millis(220))
                    .with_easing(cubic_bezier(0.22, 1.0, 0.36, 1.0)),
                |element, delta| {
                    element
                        .opacity(delta)
                        .relative()
                        .top(px(12. * (1. - delta)))
                },
            )
    }
}
