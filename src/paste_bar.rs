use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::ActiveTheme;
use gpui_kit::{
    div, img, px, rgba, Animation, AnimationExt, Context, Focusable, ImageSource, IntoElement,
    InteractiveElement, KeyDownEvent, ParentElement, Pixels, RenderImage, StatefulInteractiveElement,
    Styled, Window,
};

use crate::clipboard::preview_text;
use crate::overlay::{self, OverlayRoot};
use crate::store::ClipItem;

/// 选中移动：clamp 不回绕；len=0 → 0
pub fn move_selection(cur: usize, delta: isize, len: usize) -> usize {
    if len == 0 {
        return 0;
    }
    let cur = cur as isize;
    cur.clamp(0, len as isize - 1)
        .saturating_add(delta)
        .clamp(0, len as isize - 1) as usize
}

/// 过滤命中下标（大小写不敏感 contains；空 query = 全量）
pub fn filtered(items: &[ClipItem], q: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return (0..items.len()).collect();
    }
    items
        .iter()
        .enumerate()
        .filter(|(_, it)| preview_text(it).to_lowercase().contains(&q))
        .map(|(i, _)| i)
        .collect()
}

/// 卡片行渲染（OverlayRoot::render 委托到这里）
pub fn render(root: &mut OverlayRoot, _window: &mut Window, cx: &mut Context<OverlayRoot>) -> impl IntoElement {
    // 输入框内容 → overlay.query（渲染时同步，输入即时过滤）
    let q = root.search.read(cx).value().to_string();
    {
        let mut o = root.overlay.lock().unwrap();
        if o.query != q {
            o.query = q;
            o.selected = 0;
        }
    }
    let accent = cx.theme().colors.accent;
    let mut o = root.overlay.lock().unwrap();
    let idxs = filtered(&o.items, &o.query);
    let selected_abs = idxs.get(o.selected).copied();

    let mut row = div()
        .id("paste-row")
        .flex()
        .flex_row()
        .gap_2()
        .overflow_x_scroll()
        .flex_1();
    for i in idxs.iter() {
        let item = &o.items[*i];
        let is_sel = Some(*i) == selected_abs;
        let mut card = div()
            .w(px(150.))
            .h(px(110.))
            .flex_shrink_0()
            .rounded(px(10.))
            .overflow_hidden()
            .bg(rgba(0xFFFFFFFF))
            .p_2()
            .text_size(px(12.))
            .text_color(rgba(0x1A1A1AFF))
            .cursor_pointer();
        if is_sel {
            card = card.border_2().border_color(accent);
        } else {
            card = card.border_1().border_color(rgba(0x00000022));
        }
        if let Some(png) = &item.image_png {
            let hash = item.hash;
            if !o.thumbs.contains_key(&hash) {
                if let Some(t) = make_thumb(png) {
                    o.thumbs.insert(hash, t);
                }
            }
            if let Some(arc) = o.thumbs.get(&hash).cloned() {
                card = card.child(img(ImageSource::Render(arc)).size_full());
            }
        } else {
            let text = preview_text(item);
            let mut inner = div().h_full().overflow_hidden();
            if text.starts_with("http://") || text.starts_with("https://") {
                inner = inner.text_color(rgba(0x2563EBFF)).truncate();
            }
            card = card.child(inner.child(text));
        }
        row = row.child(card);
    }
    let row = row.with_animation(
        "pastebar-in",
        Animation::new(Duration::from_millis(150)),
        move |el, delta| {
            el.opacity(delta).relative().top(px(-16.0 * (1.0 - delta))) // 滑下+淡入
        },
    );

    let search = Input::new(&root.search.clone()).w(px(240.));

    // 顶部一行放搜索框，下面是卡片行
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap_2()
        .p_2()
        .bg(rgba(0xFFFFFFE8)) // 亮色 91% 不透明
        .child(div().flex().flex_row().justify_end().child(search))
        .child(row)
        .on_key_down(cx.listener(|root, ev: &KeyDownEvent, window, cx| {
            // 输入框聚焦时不抢键（打字/光标移动归输入框）
            let input_focused = window
                .focused(cx)
                .map(|fh| fh == root.search.focus_handle(cx))
                .unwrap_or(false);
            if input_focused {
                return;
            }
            let key = ev.keystroke.key.as_str();
            let mut o = root.overlay.lock().unwrap();
            let idxs = filtered(&o.items, &o.query);
            match key {
                "left" => {
                    if o.selected == 0 && o.items.len() == 100 {
                        // 已到最左且可能还有更早的：再取一页
                        let oldest_ts = o.items.last().map(|it| it.ts);
                        if let Some(ts) = oldest_ts {
                            if let Ok(older) = root.store.lock().unwrap().older_than(ts, 100) {
                                o.items.extend(older);
                            }
                        }
                    }
                    o.selected = move_selection(o.selected, -1, idxs.len());
                }
                "right" => o.selected = move_selection(o.selected, 1, idxs.len()),
                "enter" => {
                    drop(o);
                    paste_selected(root, cx);
                    return;
                }
                "escape" => {
                    drop(o);
                    overlay::close(&root.overlay.clone(), cx);
                    return;
                }
                k if matches!(k, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9") => {
                    let n: usize = k.parse().unwrap();
                    if n >= 1 && n <= idxs.len() {
                        o.selected = n - 1;
                    }
                }
                _ => return,
            }
            cx.stop_propagation();
        }))
}

/// 回车粘贴：写回剪贴板 → 关条 → 还焦点 → 100ms 后 Ctrl+V
fn paste_selected(root: &OverlayRoot, cx: &mut Context<OverlayRoot>) {
    let ov = root.overlay.clone();
    let focus;
    {
        let mut o = ov.lock().unwrap();
        let idxs = filtered(&o.items, &o.query);
        let Some(&abs) = idxs.get(o.selected) else { return };
        let item = &o.items[abs];
        if let Some(png) = &item.image_png {
            // 纯图片项：arboard 写回 RGBA
            if let Ok(dyn_img) = image::load_from_memory(png) {
                let rgba = dyn_img.to_rgba8();
                if let Ok(mut cb) = arboard::Clipboard::new() {
                    let _ = cb.set().image(arboard::ImageData {
                        width: rgba.width() as usize,
                        height: rgba.height() as usize,
                        bytes: std::borrow::Cow::Owned(rgba.into_raw()),
                    });
                }
            }
        } else {
            let _ = crate::platform::write_clipboard_multi(
                item.text.as_deref(),
                item.html.as_deref(),
            );
        }
        focus = o.saved_focus.take();
    }
    overlay::close(&ov, cx);
    if let Some(f) = focus {
        crate::platform::restore_focus(f);
    }
    let enigo = root.enigo.clone();
    cx.spawn(async move |_, cx| {
        cx.background_executor()
            .timer(Duration::from_millis(100))
            .await;
        if let Some(e) = enigo.lock().unwrap().as_mut() {
            use enigo::{Direction, Key, Keyboard};
            let _ = e.key(Key::Control, Direction::Press);
            let _ = e.key(Key::Unicode('v'), Direction::Click);
            let _ = e.key(Key::Control, Direction::Release);
        }
    })
    .detach();
}

fn make_thumb(png: &[u8]) -> Option<Arc<RenderImage>> {
    let dyn_img = image::load_from_memory(png).ok()?;
    let thumb = dyn_img.thumbnail(300, 300).to_rgba8();
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(thumb)])))
}
