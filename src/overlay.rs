//! 置顶快捷窗口的宿主：只负责窗口生命周期和共享状态，
//! 剪贴板的具体视图与行为都在 `paste/` 模块。

use std::sync::{Arc, Mutex};

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Pixels, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, point, px, size,
};

use crate::paste::{self, PasteState};
use crate::platform;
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
    pub settings_window: Option<AnyWindowHandle>,
    pub settings_requested: bool,
    /// 窗口创建中（句柄尚未记录）：期间 toggle 一律忽略，防连按热键开出孤儿窗口。
    pub opening: bool,
    pub saved_focus: Option<platform::SavedFocus>,
    pub store: Arc<Mutex<Store>>,
    pub paste: PasteState,
    /// 本次唤出后是否真的拿到过前台焦点。用于跳过窗口刚创建时的失焦竞态，
    /// 等真正激活过一次后，点击外部才能可靠触发自动关闭。
    pub was_active: bool,
}

pub fn overlay_state(store: Arc<Mutex<Store>>) -> Arc<Mutex<Overlay>> {
    Arc::new(Mutex::new(Overlay {
        window: None,
        settings_window: None,
        settings_requested: false,
        opening: false,
        saved_focus: None,
        store,
        paste: PasteState::default(),
        was_active: false,
    }))
}

/// 打开“设置”窗口（分类管理）。由剪贴板窗口的右上角省略号按钮设置请求标志，
/// 事件循环在主线程里真正创建窗口。
pub fn open_settings(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let existing = o.lock().unwrap().settings_window;
    if let Some(handle) = existing {
        if handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
        {
            return;
        }
        o.lock().unwrap().settings_window = None;
    }
    let bounds = Bounds::centered(None, size(px(440.), px(390.)), cx);
    let settings_for_view = o.clone();
    let task = gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(gpui_kit::TitlebarOptions {
                title: Some("设置".into()),
                ..Default::default()
            }),
            is_resizable: true,
            window_min_size: Some(size(px(400.), px(300.))),
            ..Default::default()
        },
        cx,
        move |window, cx| {
            cx.new(|cx| paste::settings::SettingsView::new(settings_for_view.clone(), window, cx))
        },
    );
    let overlay_for_task = o.clone();
    cx.spawn(async move |cx| match task.await {
        Ok((handle, _)) => {
            overlay_for_task.lock().unwrap().settings_window = Some(handle);
            let _ = handle.update(cx, move |_, window, cx| {
                window.on_window_should_close(cx, move |_window, _cx| {
                    overlay_for_task.lock().unwrap().settings_window = None;
                    true
                });
            });
        }
        Err(error) => eprintln!("打开设置窗口失败: {error:?}"),
    })
    .detach();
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
    let handle = {
        let mut state = o.lock().unwrap();
        state.saved_focus = None;
        state.window.take()
    };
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
    // 每次打开都在窗口创建前抓一次前台窗口，供双击粘贴后恢复焦点。
    state.saved_focus = platform::capture_focus();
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
                state.saved_focus = None;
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
        assert_eq!(wide.size.height, px(300.));
        assert_eq!(wide.origin.x, px(16.));
        assert_eq!(wide.origin.y, px(590.));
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
}
