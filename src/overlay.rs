//! 置顶快捷窗口的宿主：只负责窗口生命周期和共享状态，
//! 剪贴板的具体视图与行为都在 `paste/` 模块。

use std::sync::{Arc, Mutex};

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Pixels, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, point, px, size,
};

use crate::paste::{self, PasteState};
use crate::store::Store;

/// 主显示器底部居中的悬浮窗口：宽度按屏幕自适应，底边距离屏幕底部 10px。
/// 生产窗口使用 `WindowKind::PopUp`（Windows 上带 `WS_EX_TOPMOST`），
/// 所以即使覆盖任务栏区域也保持最高层级。
pub fn overlay_bounds(display: Bounds<Pixels>) -> Bounds<Pixels> {
    let width = paste::layout::overlay_width_for_screen(display.size.width.as_f32());
    let height = paste::layout::PANEL_HEIGHT;
    let x = display.origin.x.as_f32() + (display.size.width.as_f32() - width) / 2.;
    let y = (display.origin.y.as_f32() + display.size.height.as_f32()
        - height
        - paste::layout::PANEL_BOTTOM_MARGIN)
        .max(display.origin.y.as_f32());
    Bounds {
        origin: point(px(x.round()), px(y.round())),
        size: size(px(width), px(height)),
    }
}

/// 跨任务共享的快捷窗口状态（事件桥与窗口实体各持一份 Arc 克隆）。
pub struct Overlay {
    pub window: Option<AnyWindowHandle>,
    /// 设置 popover 使用独立的透明顶层窗口，因此可超出剪贴板窗口边界。
    pub settings_window: Option<AnyWindowHandle>,
    pub settings_requested: bool,
    pub settings_opening: bool,
    pub settings_active: bool,
    /// 卡片详情使用独立窗口，不再盖在剪贴板面板内部。
    pub detail_window: Option<AnyWindowHandle>,
    pub detail_requested: Option<i64>,
    pub detail_opening: bool,
    pub detail_active: bool,
    /// 剪贴板窗口失去焦点时是否自动隐藏（可在设置 popover 中切换）。
    pub auto_close: bool,
    /// 回车复制成功后是否立刻收起剪贴板窗口（持久化在 settings 表）。
    pub close_after_enter: bool,
    /// 窗口创建中（句柄尚未记录）：期间 toggle 一律忽略，防连按热键开出孤儿窗口。
    pub opening: bool,
    pub store: Arc<Mutex<Store>>,
    pub pause: Arc<std::sync::atomic::AtomicBool>,
    pub paste: PasteState,
    /// 本次唤出后是否真的拿到过前台焦点。用于跳过窗口刚创建时的失焦竞态，
    /// 等真正激活过一次后，点击外部才能可靠触发自动关闭。
    pub was_active: bool,
}

pub fn overlay_state(
    store: Arc<Mutex<Store>>,
    pause: Arc<std::sync::atomic::AtomicBool>,
) -> Arc<Mutex<Overlay>> {
    let close_after_enter = store
        .lock()
        .unwrap()
        .setting("enter_closes_window")
        .ok()
        .flatten()
        .as_deref()
        == Some("1");
    Arc::new(Mutex::new(Overlay {
        window: None,
        settings_window: None,
        settings_requested: false,
        settings_opening: false,
        settings_active: false,
        detail_window: None,
        detail_requested: None,
        detail_opening: false,
        detail_active: false,
        auto_close: true,
        close_after_enter,
        opening: false,
        store,
        pause,
        paste: PasteState::default(),
        was_active: false,
    }))
}

/// 打开/关闭锚定在右上角省略号附近的设置 popover 窗口。
pub fn toggle_settings_popup(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let (existing, overlay_window, opening) = {
        let shared = o.lock().unwrap();
        (
            shared.settings_window,
            shared.window,
            shared.settings_opening,
        )
    };
    if let Some(handle) = existing {
        o.lock().unwrap().settings_window = None;
        o.lock().unwrap().settings_active = false;
        let _ = handle.update(cx, |_, window, _| window.remove_window());
        return;
    }
    if opening || overlay_window.is_none() {
        return;
    }

    let display = cx
        .primary_display()
        .map(|display| display.bounds())
        .unwrap_or_else(|| Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1440.), px(900.)),
        });
    let panel = overlay_bounds(display);
    let width = 360.;
    // 更高的设置窗口给分类列表留出专门的滚动区域，分类多时不再只能看到一两行。
    let height = 480.;
    let x = (panel.origin.x.as_f32() + panel.size.width.as_f32() - 10. - width)
        .max(display.origin.x.as_f32() + 8.);
    let below = panel.origin.y.as_f32() + 46.;
    let bottom = display.origin.y.as_f32() + display.size.height.as_f32();
    // Prefer below the ellipsis; near the screen bottom flip above the button
    // (and outside the clipboard window) instead of being clipped.
    let y = if below + height + 8. <= bottom {
        below
    } else {
        (panel.origin.y.as_f32() + 44. - height).max(display.origin.y.as_f32() + 8.)
    };
    let bounds = Bounds {
        origin: point(px(x.round()), px(y.round())),
        size: size(px(width), px(height)),
    };
    o.lock().unwrap().settings_opening = true;
    let overlay_for_new = o.clone();
    let task = gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            kind: if crate::app::dev::enabled("GPUI_TOOLBOX_OVERLAY_NORMAL_WINDOW") {
                WindowKind::Normal
            } else {
                WindowKind::PopUp
            },
            window_background: WindowBackgroundAppearance::Transparent,
            focus: true,
            show: true,
            titlebar: None,
            is_movable: false,
            is_resizable: false,
            ..Default::default()
        },
        cx,
        move |window, cx| {
            cx.new(|cx| {
                paste::components::settings_popover::SettingsPopover::new(
                    overlay_for_new.clone(),
                    window,
                    cx,
                )
            })
        },
    );
    let overlay_for_task = o.clone();
    cx.spawn(async move |cx| match task.await {
        Ok((handle, _)) => {
            {
                let mut shared = overlay_for_task.lock().unwrap();
                shared.settings_window = Some(handle);
                shared.settings_opening = false;
                shared.settings_active = false;
            }
            let overlay_for_close = overlay_for_task.clone();
            let _ = handle.update(cx, move |_, window, cx| {
                window.on_window_should_close(cx, move |_window, cx| {
                    let overlay_window = {
                        let mut shared = overlay_for_close.lock().unwrap();
                        shared.settings_window = None;
                        shared.settings_active = false;
                        shared.settings_opening = false;
                        shared.window
                    };
                    if let Some(handle) = overlay_window {
                        let _ = handle.update(cx, |_, window, _| window.activate_window());
                    }
                    true
                });
            });
        }
        Err(error) => {
            overlay_for_task.lock().unwrap().settings_opening = false;
            eprintln!("打开设置 popover 失败: {error:?}");
        }
    })
    .detach();
}

pub fn close_settings_popup(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let handle = o.lock().unwrap().settings_window.take();
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

/// 查看详情：在独立顶层窗口中打开，不再占用剪贴板面板内部空间。
pub fn open_detail_window(o: &Arc<Mutex<Overlay>>, item_id: i64, cx: &mut App) {
    let (existing, overlay_window, opening) = {
        let shared = o.lock().unwrap();
        (shared.detail_window, shared.window, shared.detail_opening)
    };
    if opening || overlay_window.is_none() {
        return;
    }
    if let Some(handle) = existing {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }

    let display = cx
        .primary_display()
        .map(|display| display.bounds())
        .unwrap_or_else(|| Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1440.), px(900.)),
        });
    let width = 760_f32.min(display.size.width.as_f32() - 80.).max(320.);
    let height = 560_f32.min(display.size.height.as_f32() - 80.).max(260.);
    let x = display.origin.x.as_f32() + (display.size.width.as_f32() - width) / 2.;
    let y = display.origin.y.as_f32() + (display.size.height.as_f32() - height) / 2.;
    let bounds = Bounds {
        origin: point(px(x.round()), px(y.round())),
        size: size(px(width), px(height)),
    };

    o.lock().unwrap().detail_opening = true;
    let overlay_for_new = o.clone();
    let task = gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            kind: if crate::app::dev::enabled("GPUI_TOOLBOX_OVERLAY_NORMAL_WINDOW") {
                WindowKind::Normal
            } else {
                WindowKind::PopUp
            },
            window_background: WindowBackgroundAppearance::Transparent,
            focus: true,
            show: true,
            titlebar: None,
            is_movable: true,
            is_resizable: false,
            ..Default::default()
        },
        cx,
        move |window, cx| {
            cx.new(|cx| {
                paste::components::detail_dialog::DetailWindow::new(
                    overlay_for_new.clone(),
                    item_id,
                    window,
                    cx,
                )
            })
        },
    );
    let overlay_for_task = o.clone();
    cx.spawn(async move |cx| match task.await {
        Ok((handle, _)) => {
            {
                let mut shared = overlay_for_task.lock().unwrap();
                if shared.window.is_none() {
                    shared.detail_opening = false;
                    drop(shared);
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                    return;
                }
                shared.detail_window = Some(handle);
                shared.detail_opening = false;
                shared.detail_active = false;
            }
            let overlay_for_close = overlay_for_task.clone();
            let _ = handle.update(cx, move |_, window, cx| {
                window.on_window_should_close(cx, move |_window, cx| {
                    let overlay_window = {
                        let mut shared = overlay_for_close.lock().unwrap();
                        shared.detail_window = None;
                        shared.detail_active = false;
                        shared.detail_opening = false;
                        shared.window
                    };
                    if let Some(handle) = overlay_window {
                        let _ = handle.update(cx, |_, window, _| window.activate_window());
                    }
                    true
                });
            });
        }
        Err(error) => {
            overlay_for_task.lock().unwrap().detail_opening = false;
            eprintln!("打开卡片详情窗口失败: {error:?}");
        }
    })
    .detach();
}

pub fn close_detail_window(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let handle = {
        let mut shared = o.lock().unwrap();
        shared.detail_active = false;
        shared.detail_opening = false;
        shared.detail_window.take()
    };
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

/// 唤出/隐藏快捷窗口。
pub fn toggle(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let is_open = o.lock().unwrap().window.is_some();
    if is_open {
        close(o, cx);
    } else {
        open(o, cx);
    }
}

/// 隐藏即关窗（gpui 0.3 无 Window::hide）；焦点对象随之失效，一并清除。
pub fn close(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let (handle, settings_handle, detail_handle) = {
        let mut state = o.lock().unwrap();
        state.detail_requested = None;
        state.detail_opening = false;
        state.detail_active = false;
        (
            state.window.take(),
            state.settings_window.take(),
            state.detail_window.take(),
        )
    };
    if let Some(handle) = detail_handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
    if let Some(handle) = settings_handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
    if let Some(handle) = handle {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
}

/// 唤出：在主显示器最底部居中显示悬浮面板；期间 opening=true 防重入。
pub fn open(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let display_bounds = cx
        .primary_display()
        .map(|display| display.bounds())
        .unwrap_or_else(|| Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1440.), px(900.)),
        });
    // 先在 overlay 锁外读库，避免和后台轮询/粘贴动作的锁顺序互相等待。
    let store = o.lock().unwrap().store.clone();
    let (items, categories, category_items) = {
        let guard = store.lock().unwrap();
        (
            guard
                .recent(paste::layout::PAGE_SIZE as i64)
                .unwrap_or_default(),
            guard.categories().unwrap_or_default(),
            guard.category_items().unwrap_or_default(),
        )
    };
    let rect = overlay_bounds(display_bounds);

    let mut state = o.lock().unwrap();
    if state.window.is_some() || state.opening {
        return;
    }
    state.opening = true;
    state.paste.reset(items);
    state.paste.set_categories(categories, category_items);
    state.was_active = false;
    drop(state);

    let overlay_for_build = o.clone();
    let task = gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(rect)),
            // 生产是工具浮窗（Windows 上 = WS_EX_TOOLWINDOW | WS_EX_TOPMOST）。
            // 自动化截图工具不会列出工具浮窗，因此视觉验收时可通过环境变量临时用普通顶层窗口。
            kind: if crate::app::dev::enabled("GPUI_TOOLBOX_OVERLAY_NORMAL_WINDOW") {
                WindowKind::Normal
            } else {
                WindowKind::PopUp
            },
            window_background: WindowBackgroundAppearance::Transparent,
            focus: true,
            show: true,
            titlebar: None,
            is_movable: false,
            is_resizable: false,
            ..Default::default()
        },
        cx,
        move |window, cx| paste::create_root(overlay_for_build.clone(), window, cx),
    );

    let overlay_for_task = o.clone();
    cx.spawn(async move |cx| {
        let result = task.await;
        let mut state = overlay_for_task.lock().unwrap();
        state.opening = false; // 成功/失败都要复位，否则热键永久失效
        match result {
            Ok((handle, _)) => {
                state.window = Some(handle);
                drop(state);
                // `WindowOptions::focus` 只是创建时的请求；再显式激活一次，
                // 保证从其他应用唤出时面板真正拿到前台焦点，之后点击外部
                // 才能可靠触发失焦自动关闭。
                let _ = handle.update(cx, |_, window, _| window.activate_window());
            }
            Err(error) => {
                eprintln!("打开剪贴板面板失败: {error:?}");
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_bounds_sits_on_screen_bottom_centered() {
        let display = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1440.), px(900.)),
        };
        let wide = overlay_bounds(display);
        assert_eq!(wide.size.width, px(1408.));
        assert_eq!(wide.size.height, px(paste::layout::PANEL_HEIGHT));
        assert_eq!(wide.origin.x, px(16.));
        assert_eq!(
            wide.origin.y,
            px(900. - paste::layout::PANEL_HEIGHT - paste::layout::PANEL_BOTTOM_MARGIN)
        );
        assert_eq!(
            wide.origin.y + wide.size.height + px(paste::layout::PANEL_BOTTOM_MARGIN),
            display.origin.y + display.size.height
        );

        // 98% 的宽度比例在更宽的屏幕上真正生效，而不是总被 16px 边距兜底限制。
        let wide_display = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1920.), px(1080.)),
        };
        let wide_screen = overlay_bounds(wide_display);
        assert_eq!(wide_screen.size.width, px(1882.));
        assert_eq!(wide_screen.origin.x, px(19.));

        // 小屏宽度受屏幕限制，仍保持 16px 边距和居中。
        let small = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(800.), px(600.)),
        };
        let narrow = overlay_bounds(small);
        assert_eq!(narrow.size.width, px(768.));
        assert_eq!(narrow.origin.x, px(16.));

        // 极端小屏不能让 y 变成负数。
        let tiny = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(300.), px(200.)),
        };
        let t = overlay_bounds(tiny);
        assert_eq!(t.size.width, px(300.));
        assert_eq!(t.origin.y, px(0.));
    }

    #[test]
    fn overlay_loads_enter_closes_window_setting() {
        let dir = tempfile::tempdir().unwrap();
        let store = Arc::new(Mutex::new(
            Store::open(&dir.path().join("settings.db")).unwrap(),
        ));
        store
            .lock()
            .unwrap()
            .set_setting("enter_closes_window", "1")
            .unwrap();
        let state = overlay_state(store, Arc::new(std::sync::atomic::AtomicBool::new(false)));
        assert!(state.lock().unwrap().close_after_enter);
    }
}
