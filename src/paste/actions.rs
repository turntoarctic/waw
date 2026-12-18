//! 剪贴板面板的所有状态变更和系统副作用。
//!
//! 统一锁顺序：先拿到需要的数据并释放 `overlay` 锁，再访问 Store/系统剪贴板；
//! 绝不在持有 overlay 锁时执行 IO，避免和后台轮询/打开窗口互相等待。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::{Context, Focusable as _, KeyDownEvent, Window};

use super::layout::PAGE_SIZE;
use super::model::Filter;
use super::{CardMenu, ColorPickerState, PasteRoot, ToastKind};
use crate::overlay::{self, Overlay};
use crate::platform;
use crate::store::ClipItem;

gpui_kit::actions!(clipboard_panel, [PreviousCategory, NextCategory]);

/// 键盘监听在窗口事件分发栈中运行；此时直接 update/remove 当前窗口会失败。
/// 用一个极短的后台定时器离开本轮按键分发，再在 App 上下文里关闭窗口。
fn close_overlay_deferred(state: Arc<Mutex<Overlay>>, cx: &mut Context<PasteRoot>) {
    cx.spawn(async move |_weak, cx| {
        cx.background_executor()
            .timer(Duration::from_millis(10))
            .await;
        cx.update(|cx| overlay::close(&state, cx));
    })
    .detach();
}

/// 让当前分类按钮在分类过多、需要横向滚动时保持可见。
fn scroll_active_category(root: &PasteRoot) {
    let index = {
        let shared = root.overlay.lock().unwrap();
        if let Some(category_id) = shared.paste.active_category {
            shared
                .paste
                .categories
                .iter()
                .position(|category| category.id == category_id)
                .unwrap_or(0)
        } else {
            0
        }
    };
    root.category_scroll.scroll_to_item(index);
}

/// 在「剪贴板」与自定义分类之间循环切换。
pub fn cycle_filter(root: &mut PasteRoot, forward: bool, cx: &mut Context<PasteRoot>) {
    root.overlay.lock().unwrap().paste.cycle_category(forward);
    root.scroll.scroll_to_item(0);
    scroll_active_category(root);
    root.clear_toast();
    cx.notify();
}

pub fn focus_search(root: &mut PasteRoot, window: &mut Window, cx: &mut Context<PasteRoot>) {
    root.search.update(cx, |state, cx| state.focus(window, cx));
    cx.notify();
}

pub fn focus_root(root: &PasteRoot, window: &mut Window, cx: &mut Context<PasteRoot>) {
    window.focus(&root.focus_handle, cx);
    cx.notify();
}

/// 搜索未展开时直接输入一个字符：展开搜索框并把它作为第一个查询字符。
pub fn open_search_with_char(
    root: &mut PasteRoot,
    ch: &str,
    window: &mut Window,
    cx: &mut Context<PasteRoot>,
) {
    let query = ch.to_string();
    root.overlay.lock().unwrap().paste.set_query(query.clone());
    root.search.update(cx, |state, cx| {
        state.set_value(query, window, cx);
        state.focus(window, cx);
    });
    root.scroll.scroll_to_item(0);
    root.clear_toast();
    cx.notify();
}

/// 根节点 capture 键盘处理。搜索框输入只收到没被这里消费的按键。
pub fn handle_key_down(
    root: &mut PasteRoot,
    ev: &KeyDownEvent,
    window: &mut Window,
    cx: &mut Context<PasteRoot>,
) {
    let key = ev.keystroke.key.as_str();
    let mods = ev.keystroke.modifiers;
    let command = mods.control || mods.platform;
    let navigation_mods = mods.control || mods.alt || mods.platform || mods.function;
    let search_focused = root.search.focus_handle(cx).is_focused(window);
    if root.color_picker.is_some() && !ev.is_held && key == "escape" {
        close_color_picker(root, window, cx);
        cx.stop_propagation();
        return;
    }
    // 分类改名输入框聚焦时，把按键完整交给输入控件（含回车提交和光标移动）。
    if root.category_input.focus_handle(cx).is_focused(window) {
        return;
    }
    if root.detail_item.is_some() {
        if !ev.is_held && key == "escape" {
            root.detail_item = None;
            cx.notify();
            cx.stop_propagation();
        }
        return;
    }
    if root.card_menu.is_some() {
        if !ev.is_held && key == "escape" {
            root.card_menu = None;
            cx.notify();
            cx.stop_propagation();
        }
        return;
    }

    // 初始状态焦点在面板根节点上，直接输入任意可见字符会展开搜索框并开始搜索。
    if !search_focused
        && !ev.is_held
        && !mods.control
        && !mods.alt
        && !mods.platform
        && !mods.function
        && let Some(text) = ev
            .keystroke
            .key_char
            .as_deref()
            .filter(|text| !text.is_empty() && !text.chars().any(char::is_control))
    {
        open_search_with_char(root, text, window, cx);
        cx.stop_propagation();
        return;
    }

    // Ctrl+← / Ctrl+→ 在全部、文本、链接、图片、收藏之间循环切换。
    if mods.control
        && !mods.alt
        && !mods.platform
        && !mods.function
        && matches!(key, "left" | "right")
    {
        let forward = key == "right";
        cycle_filter(root, forward, cx);
        cx.stop_propagation();
        return;
    }

    // Enter / Esc 的按住重复不再触发：避免一次长按发出多次复制。
    if !ev.is_held {
        match key {
            "escape" => {
                let has_query = !root.overlay.lock().unwrap().paste.query.is_empty();
                if has_query {
                    clear_search(root, window, cx);
                } else if search_focused {
                    // 搜索已展开且没有查询词：先收起搜索，第二次 Esc 才关窗。
                    focus_root(root, window, cx);
                } else {
                    close_overlay_deferred(root.overlay.clone(), cx);
                }
                cx.stop_propagation();
                return;
            }
            "enter" => {
                copy_selected(root, cx);
                cx.stop_propagation();
                return;
            }
            _ => {}
        }

        if key.eq_ignore_ascii_case("p") && command && !mods.alt && !mods.function {
            if let Some(id) = selected_id(root) {
                toggle_pin(root, id, cx);
            }
            cx.stop_propagation();
            return;
        }

        if (mods.control || mods.alt)
            && !mods.platform
            && let Ok(number) = key.parse::<usize>()
            && (1..=9).contains(&number)
        {
            select_position(root, number - 1, cx);
            cx.stop_propagation();
            return;
        }

        // 搜索框聚焦时，裸 Delete 会被输入框的编辑键位提前吃掉，到不了根节点；
        // 所以单条删除统一用带修饰键的 Ctrl/Del 组合（Cmd+D on macOS）。
        if key.eq_ignore_ascii_case("d") && command && !mods.alt && !mods.function {
            if let Some(id) = selected_id(root) {
                delete_item(root, id, cx);
            }
            cx.stop_propagation();
            return;
        }
        // 没有输入焦点时保留裸 Delete 作为兼容路径。
        if key == "delete" && !command && !mods.alt && !mods.function {
            if let Some(id) = selected_id(root) {
                delete_item(root, id, cx);
            }
            cx.stop_propagation();
            return;
        }
    }

    if navigation_mods {
        return;
    }
    match key {
        "left" => {
            select_delta(root, -1, cx);
            cx.stop_propagation();
        }
        "right" => {
            select_delta(root, 1, cx);
            cx.stop_propagation();
        }
        "home" => {
            select_position(root, 0, cx);
            cx.stop_propagation();
        }
        "end" => {
            let last = root
                .overlay
                .lock()
                .unwrap()
                .paste
                .visible()
                .len()
                .saturating_sub(1);
            select_position(root, last, cx);
            cx.stop_propagation();
        }
        _ => {}
    }
}

fn selected_id(root: &PasteRoot) -> Option<i64> {
    root.overlay.lock().unwrap().paste.selected_id()
}

pub fn select_delta(root: &mut PasteRoot, delta: isize, cx: &mut Context<PasteRoot>) {
    let (position, len) = {
        let mut shared = root.overlay.lock().unwrap();
        let paste = &mut shared.paste;
        let len = paste.visible().len();
        let position = paste.move_selection_by(delta);
        (position, len)
    };
    root.scroll.scroll_to_item(position);
    root.clear_toast();
    cx.notify();

    // 选到已加载区域的末端附近时，静默拉取更早的 100 条。
    if len > 0 && position + 3 >= len {
        load_more(root, cx);
    }
}

pub fn select_position(root: &mut PasteRoot, position: usize, cx: &mut Context<PasteRoot>) {
    let (position, len) = {
        let mut shared = root.overlay.lock().unwrap();
        let paste = &mut shared.paste;
        let len = paste.visible().len();
        if len == 0 {
            return;
        }
        let position = position.min(len - 1);
        paste.selected = position;
        (position, len)
    };
    root.scroll.scroll_to_item(position);
    root.clear_toast();
    cx.notify();
    if position + 3 >= len {
        load_more(root, cx);
    }
}

fn commit_pending_category_draft(root: &mut PasteRoot, cx: &mut Context<PasteRoot>) {
    if root.draft_category_id.is_some() {
        let name = root.category_input.read(cx).value().to_string();
        commit_category_rename(root, &name, cx);
    }
}

pub fn select_by_id(root: &mut PasteRoot, id: i64, cx: &mut Context<PasteRoot>) {
    commit_pending_category_draft(root, cx);
    root.card_menu = None;
    let position = {
        let mut shared = root.overlay.lock().unwrap();
        let paste = &mut shared.paste;
        if paste.select_id(id) {
            Some(paste.selected)
        } else {
            None
        }
    };
    if let Some(position) = position {
        root.scroll.scroll_to_item(position);
        root.clear_toast();
        cx.notify();
    }
}

pub fn select_filter(root: &mut PasteRoot, filter: Filter, cx: &mut Context<PasteRoot>) {
    commit_pending_category_draft(root, cx);
    root.overlay.lock().unwrap().paste.select_filter(filter);
    // 过滤后的列表从第一张开始展示，重置滚动位置，避免保留旧列表的偏移。
    root.scroll.scroll_to_item(0);
    scroll_active_category(root);
    root.clear_toast();
    cx.notify();
}

pub fn select_category(root: &mut PasteRoot, category_id: i64, cx: &mut Context<PasteRoot>) {
    commit_pending_category_draft(root, cx);
    root.overlay
        .lock()
        .unwrap()
        .paste
        .select_category(category_id);
    root.scroll.scroll_to_item(0);
    scroll_active_category(root);
    root.clear_toast();
    cx.notify();
}

pub fn open_card_menu(
    root: &mut PasteRoot,
    item_id: i64,
    position: gpui_kit::Point<gpui_kit::Pixels>,
    cx: &mut Context<PasteRoot>,
) {
    {
        let mut shared = root.overlay.lock().unwrap();
        shared.paste.select_id(item_id);
        root.card_menu = Some(CardMenu {
            item_id,
            x: position.x.as_f32(),
            y: position.y.as_f32(),
            show_move: false,
        });
        root.detail_item = None;
    }
    root.clear_toast();
    cx.notify();
}

pub fn show_card_menu_move(root: &mut PasteRoot, cx: &mut Context<PasteRoot>) {
    if let Some(menu) = root.card_menu.as_mut() {
        menu.show_move = true;
        cx.notify();
    }
}

pub fn close_card_menu(root: &mut PasteRoot, cx: &mut Context<PasteRoot>) {
    if root.card_menu.take().is_some() {
        cx.notify();
    }
}

pub fn open_card_detail(root: &mut PasteRoot, item_id: i64, cx: &mut Context<PasteRoot>) {
    root.card_menu = None;
    root.detail_item = Some(item_id);
    root.detail_scroll = gpui_kit::ScrollHandle::new();
    cx.notify();
}

pub fn close_card_detail(root: &mut PasteRoot, cx: &mut Context<PasteRoot>) {
    if root.detail_item.take().is_some() {
        cx.notify();
    }
}

/// 把卡片移动到分类：一个条目只属于一个自定义分类；`None` 表示移回默认「剪贴板」。
pub fn move_item_to_category(
    root: &mut PasteRoot,
    item_id: i64,
    target: Option<i64>,
    cx: &mut Context<PasteRoot>,
) {
    let saved = {
        let store = root.store.lock().unwrap();
        store.move_item_to_category(item_id, target)
    };
    if let Err(error) = saved {
        root.show_toast(ToastKind::Error, format!("移动失败：{error}"), cx);
        return;
    }
    let (label, selected) = {
        let mut shared = root.overlay.lock().unwrap();
        let label = target
            .and_then(|category_id| {
                shared
                    .paste
                    .categories
                    .iter()
                    .find(|category| category.id == category_id)
                    .map(|category| category.name.clone())
            })
            .unwrap_or_else(|| "剪贴板".to_string());
        shared.paste.move_item_membership(item_id, target);
        (label, shared.paste.selected)
    };
    root.card_menu = None;
    root.scroll.scroll_to_item(selected);
    root.clear_toast();
    cx.notify();
    let text = if target.is_some() {
        format!("已移动到「{label}」")
    } else {
        "已移回剪贴板".to_string()
    };
    root.show_toast(ToastKind::Success, text, cx);
}

/// 右上角省略号：请求事件循环打开（或在已打开时关闭）独立透明 popover 窗口。
pub fn toggle_settings(root: &mut PasteRoot, window: &mut Window, cx: &mut Context<PasteRoot>) {
    let _ = window;
    root.overlay.lock().unwrap().settings_requested = true;
    cx.notify();
}

/// 顶部加号：新建一个空分类（不复制当前可见条目），同时在分类行直接显示改名输入框。
/// 输入框按回车或失焦时由 `commit_category_rename` 落库。
pub fn create_category(root: &mut PasteRoot, window: &mut Window, cx: &mut Context<PasteRoot>) {
    if root.draft_category_id.is_some() {
        let pending_name = root.category_input.read(cx).value().to_string();
        commit_category_rename(root, &pending_name, cx);
    }
    root.color_picker = None;
    let existing_names = {
        let shared = root.overlay.lock().unwrap();
        let paste = &shared.paste;
        paste
            .categories
            .iter()
            .map(|category| category.name.clone())
            .collect::<Vec<_>>()
    };

    let mut name = "新分类".to_string();
    if existing_names.contains(&name) {
        let mut suffix = 2usize;
        loop {
            let candidate = format!("新分类 {suffix}");
            if !existing_names.contains(&candidate) {
                name = candidate;
                break;
            }
            suffix += 1;
        }
    }
    let color = (existing_names.len() % crate::ui::theme::CATEGORY_COLORS.len()) as u8;

    let created = {
        let store = root.store.lock().unwrap();
        store.create_category(&name, color, &[])
    };
    let category = match created {
        Ok(category) => category,
        Err(error) => {
            root.show_toast(ToastKind::Error, format!("新增分类失败：{error}"), cx);
            return;
        }
    };

    {
        let mut shared = root.overlay.lock().unwrap();
        shared.paste.categories.push(category.clone());
        shared.paste.category_items.insert(category.id, Vec::new());
        shared.paste.query.clear();
        shared.paste.select_category(category.id);
    }
    root.search
        .update(cx, |state, cx| state.set_value("", window, cx));
    root.draft_category_id = Some(category.id);
    root.category_input.update(cx, |state, cx| {
        state.set_value(category.name.clone(), window, cx);
        state.select_all(window, cx);
        state.focus(window, cx);
    });
    root.scroll.scroll_to_item(0);
    scroll_active_category(root);
    root.clear_toast();
    cx.notify();
}

pub fn toggle_color_picker(
    root: &mut PasteRoot,
    category_id: i64,
    position: gpui_kit::Point<gpui_kit::Pixels>,
    cx: &mut Context<PasteRoot>,
) {
    let open = root
        .color_picker
        .is_some_and(|picker| picker.category_id == category_id);
    root.color_picker = (!open).then_some(ColorPickerState {
        category_id,
        x: position.x.as_f32(),
        y: position.y.as_f32(),
    });
    cx.notify();
}

pub fn close_color_picker(root: &mut PasteRoot, window: &mut Window, cx: &mut Context<PasteRoot>) {
    if root.color_picker.take().is_some() {
        if root.draft_category_id.is_some() {
            root.category_input.update(cx, |state, cx| {
                state.focus(window, cx);
            });
        }
        cx.notify();
    }
}

/// 在新建分类的行内输入框或设置 popover 的编辑行里选择圆点颜色。
pub fn set_category_color(
    root: &mut PasteRoot,
    category_id: i64,
    color: u8,
    window: &mut Window,
    cx: &mut Context<PasteRoot>,
) {
    let saved = {
        let store = root.store.lock().unwrap();
        store.set_category_color(category_id, color)
    };
    match saved {
        Ok(true) => {
            if let Some(category) = root
                .overlay
                .lock()
                .unwrap()
                .paste
                .categories
                .iter_mut()
                .find(|category| category.id == category_id)
            {
                category.color = color;
            }
            root.color_picker = None;
            if root.draft_category_id == Some(category_id) {
                root.category_input.update(cx, |state, cx| {
                    state.focus(window, cx);
                });
            }
            cx.notify();
        }
        Err(error) => {
            root.show_toast(ToastKind::Error, format!("保存分类颜色失败：{error}"), cx);
        }
        Ok(false) => {}
    }
}

/// 分类行内改名：回车或失去焦点时保存；空名回退到「新分类」，重名自动追加序号。
pub fn commit_category_rename(root: &mut PasteRoot, raw_name: &str, cx: &mut Context<PasteRoot>) {
    let Some(category_id) = root.draft_category_id.take() else {
        return;
    };
    root.color_picker = None;
    let raw_name = raw_name.trim();
    let base_name: String = if raw_name.is_empty() {
        "新分类".to_string()
    } else {
        raw_name.chars().take(24).collect()
    };
    let (current_name, existing_names) = {
        let shared = root.overlay.lock().unwrap();
        let current_name = shared
            .paste
            .categories
            .iter()
            .find(|category| category.id == category_id)
            .map(|category| category.name.clone())
            .unwrap_or_default();
        let existing_names = shared
            .paste
            .categories
            .iter()
            .filter(|category| category.id != category_id)
            .map(|category| category.name.clone())
            .collect::<Vec<_>>();
        (current_name, existing_names)
    };
    let mut name = base_name.clone();
    if existing_names.contains(&name) {
        let mut suffix = 2usize;
        loop {
            let candidate = format!("{base_name} {suffix}");
            if !existing_names.contains(&candidate) {
                name = candidate;
                break;
            }
            suffix += 1;
        }
    }
    if name != current_name {
        let renamed = {
            let store = root.store.lock().unwrap();
            store.rename_category(category_id, &name)
        };
        match renamed {
            Ok(_) => {
                let mut shared = root.overlay.lock().unwrap();
                if let Some(category) = shared
                    .paste
                    .categories
                    .iter_mut()
                    .find(|category| category.id == category_id)
                {
                    category.name = name;
                }
            }
            Err(error) => {
                root.show_toast(ToastKind::Error, format!("重命名分类失败：{error}"), cx);
                return;
            }
        }
    }
    cx.notify();
}

pub fn clear_search(root: &mut PasteRoot, window: &mut Window, cx: &mut Context<PasteRoot>) {
    // 不要把 set_value 放进 overlay 锁里：它是 UI 实体的回调，内部还会 notify。
    root.search
        .update(cx, |state, cx| state.set_value("", window, cx));
    root.overlay.lock().unwrap().paste.set_query("");
    root.scroll.scroll_to_item(0);
    root.clear_toast();
    root.search.update(cx, |state, cx| state.focus(window, cx));
    cx.notify();
}

/// 置顶/取消置顶当前条目；写库成功后才更新 UI，置顶项会移动到列表最前。
pub fn toggle_pin(root: &mut PasteRoot, id: i64, cx: &mut Context<PasteRoot>) {
    let pinned = {
        let shared = root.overlay.lock().unwrap();
        shared
            .paste
            .items
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.pinned)
    };
    let Some(pinned) = pinned else {
        return;
    };
    let updated = root
        .store
        .lock()
        .unwrap()
        .set_pinned(id, !pinned)
        .ok()
        .flatten();
    let Some(updated) = updated else {
        root.show_toast(ToastKind::Error, "置顶失败，请稍后重试", cx);
        return;
    };

    let position = {
        let mut shared = root.overlay.lock().unwrap();
        shared.paste.replace_item(updated);
        shared.paste.selected
    };
    root.scroll.scroll_to_item(position);
    root.clear_toast();
    cx.notify();
}

/// 删除单条历史；不弹确认，交给 Ctrl/Cmd+D 或预览面板的垃圾桶按钮触发。
pub fn delete_item(root: &mut PasteRoot, id: i64, cx: &mut Context<PasteRoot>) {
    let removed = root.store.lock().unwrap().delete(id).unwrap_or(false);
    if !removed {
        root.show_toast(ToastKind::Error, "删除失败，请稍后重试", cx);
        return;
    }
    let position = {
        let mut shared = root.overlay.lock().unwrap();
        shared.paste.remove_item(id);
        shared.paste.selected
    };
    root.scroll.scroll_to_item(position);
    root.clear_toast();
    cx.notify();
}

/// 回车行为：把选中项写回剪贴板；默认显示「复制成功」并保持打开，
/// 设置里开启 `close_after_enter` 后则在复制成功后直接关闭面板。
pub fn copy_selected(root: &mut PasteRoot, cx: &mut Context<PasteRoot>) {
    let item = {
        let shared = root.overlay.lock().unwrap();
        let paste = &shared.paste;
        let Some(&absolute) = paste.visible().get(paste.selected) else {
            return;
        };
        paste.items[absolute].clone()
    };

    match write_item_to_clipboard(&item) {
        Ok(()) => {
            let close_after_copy = root.overlay.lock().unwrap().close_after_enter;
            if close_after_copy {
                close_overlay_deferred(root.overlay.clone(), cx);
            } else {
                root.show_toast(ToastKind::Success, "复制成功", cx);
            }
        }
        Err(error) => {
            root.show_toast(ToastKind::Error, format!("写入剪贴板失败：{error}"), cx);
        }
    }
}

/// 双击卡片：写回剪贴板后关闭面板，并在捕获到外部焦点时模拟 Ctrl/Cmd+V。
pub fn paste_and_close(root: &mut PasteRoot, cx: &mut Context<PasteRoot>) {
    let prepared = {
        let mut shared = root.overlay.lock().unwrap();
        let paste = &shared.paste;
        let Some(&absolute) = paste.visible().get(paste.selected) else {
            return;
        };
        let item = paste.items[absolute].clone();
        let saved_focus = shared.saved_focus.take();
        (item, saved_focus)
    };
    let (item, saved_focus) = prepared;

    if let Err(error) = write_item_to_clipboard(&item) {
        // 写回失败时保持面板打开，并把焦点令牌还回去，方便用户直接重试。
        root.overlay.lock().unwrap().saved_focus = saved_focus;
        root.show_toast(ToastKind::Error, format!("写入剪贴板失败：{error}"), cx);
        return;
    }

    let had_focus = saved_focus.is_some();
    overlay::close(&root.overlay, cx);
    if let Some(focus) = saved_focus {
        let _ = platform::restore_focus(focus);
    }
    if !had_focus {
        return;
    }

    let enigo = root.enigo.clone();
    cx.spawn(async move |_, cx| {
        // 等前台窗口恢复后再发按键；这是刻意保留的短延迟。
        cx.background_executor()
            .timer(Duration::from_millis(120))
            .await;
        if let Some(enigo) = enigo.lock().unwrap().as_mut() {
            use enigo::{Direction, Key, Keyboard as _};
            let _ = enigo.key(Key::Control, Direction::Press);
            let _ = enigo.key(Key::Unicode('v'), Direction::Click);
            let _ = enigo.key(Key::Control, Direction::Release);
        }
    })
    .detach();
}

fn write_item_to_clipboard(item: &ClipItem) -> anyhow::Result<()> {
    if let Some(png) = &item.image_png {
        let decoded = image::load_from_memory(png)?;
        let rgba = decoded.to_rgba8();
        let _clipboard_guard = crate::clipboard::lock_clipboard();
        let mut clipboard = arboard::Clipboard::new()?;
        clipboard.set().image(arboard::ImageData {
            width: rgba.width() as usize,
            height: rgba.height() as usize,
            bytes: std::borrow::Cow::Owned(rgba.into_raw()),
        })?;
        return Ok(());
    }

    anyhow::ensure!(
        item.text.is_some() || item.html.is_some(),
        "该记录没有可写入的文本内容"
    );
    let _clipboard_guard = crate::clipboard::lock_clipboard();
    platform::write_clipboard_multi(item.text.as_deref(), item.html.as_deref())
}

/// 从 Store 读取更早一页历史并合并进内存。仅在已加载到 100 条时启用。
pub fn load_more(root: &mut PasteRoot, cx: &mut Context<PasteRoot>) {
    let (oldest_ts, keep_id) = {
        let shared = root.overlay.lock().unwrap();
        let paste = &shared.paste;
        if !paste.has_more || paste.items.len() < PAGE_SIZE {
            return;
        }
        let Some(oldest_ts) = paste.items.iter().map(|item| item.ts).min() else {
            return;
        };
        (oldest_ts, paste.selected_id())
    };
    let older = root
        .store
        .lock()
        .unwrap()
        .older_than(oldest_ts, PAGE_SIZE as i64)
        .unwrap_or_default();

    let (new_position, changed) = {
        let mut shared = root.overlay.lock().unwrap();
        let paste = &mut shared.paste;
        let fetched = older.len();
        let mut changed = false;
        for item in older {
            if !paste.items.iter().any(|existing| existing.id == item.id) {
                paste.items.push(item);
                changed = true;
            }
        }
        paste.has_more = fetched >= PAGE_SIZE;
        if changed {
            paste.reindex_preserving(keep_id);
        }
        (paste.selected, changed)
    };

    if changed {
        root.scroll.scroll_to_item(new_position);
        cx.notify();
    }
}
