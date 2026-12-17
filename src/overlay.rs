use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// 显式导入而非 glob：gpui 的 `test` 属性宏会覆盖内置 #[test] 导致递归展开炸掉
use gpui_kit::component::input::InputState;
use gpui_kit::{
    div, point, px, rgba, size, App, AppContext, AnyWindowHandle, Bounds, Context, Entity,
    IntoElement, ParentElement, Pixels, Render, RenderImage, Window,
    WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions,
};

use crate::platform;
use crate::paste_bar;
use crate::store::{ClipItem, Store};

pub enum OverlayMode {
    Clipboard,
}

pub fn overlay_rect(display: Bounds<Pixels>, height: f32) -> Bounds<Pixels> {
    Bounds {
        origin: point(px(0.), display.origin.y),
        size: size(display.size.width, px(height)),
    }
}

/// 跨任务共享的快捷条状态（事件桥与窗口实体各持一份 Arc<Mutex> 克隆）
pub struct Overlay {
    pub mode: OverlayMode,
    pub window: Option<AnyWindowHandle>,
    /// 窗口创建中（句柄尚未记录）：期间 toggle 一律忽略，防连按 Alt+V 开出孤儿窗口
    pub opening: bool,
    pub items: Vec<ClipItem>,
    pub selected: usize,
    pub query: String,
    pub thumbs: HashMap<u64, Arc<RenderImage>>,
    pub saved_focus: Option<platform::SavedFocus>,
    pub store: Arc<Mutex<Store>>,
}

/// gpui 窗口实体：每次唤出重建；Render 按 mode 分发到对应工具视图
pub struct OverlayRoot {
    pub overlay: Arc<Mutex<Overlay>>,
    pub store: Arc<Mutex<Store>>,
    pub search: Entity<InputState>,
    pub enigo: Arc<Mutex<Option<enigo::Enigo>>>,
}

pub fn overlay_state(store: Arc<Mutex<Store>>) -> Arc<Mutex<Overlay>> {
    Arc::new(Mutex::new(Overlay {
        mode: OverlayMode::Clipboard,
        window: None,
        opening: false,
        items: Vec::new(),
        selected: 0,
        query: String::new(),
        thumbs: HashMap::new(),
        saved_focus: None,
        store,
    }))
}

/// 唤出/隐藏快捷条
pub fn toggle(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let is_open = o.lock().unwrap().window.is_some();
    if is_open {
        close(o, cx);
    } else {
        open(o, cx);
    }
}

/// 隐藏即关窗（gpui 0.3 无 Window::hide）；焦点对象随之失效，一并清除
pub fn close(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let handle = {
        let mut s = o.lock().unwrap();
        s.saved_focus = None;
        s.window.take()
    };
    if let Some(h) = handle {
        let _ = h.update(cx, |_, window, _| window.remove_window());
    }
}

/// 唤出：按主显示器计算位置，重建窗口；期间 opening=true 防重入
pub fn open(o: &Arc<Mutex<Overlay>>, cx: &mut App) {
    let display_bounds = cx
        .primary_display()
        .map(|d| d.bounds())
        .unwrap_or_else(|| Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1440.), px(900.)),
        });
    let rect = overlay_rect(display_bounds, 180.0);
    let store_arc = o.lock().unwrap().store.clone();
    let store = store_arc.lock().unwrap();
    let mut s = o.lock().unwrap();
    if s.window.is_some() || s.opening {
        return;
    }
    s.opening = true;
    // 每次打开都重新捕获前台窗口（工具箱按钮打开时捕获到的是工具箱自身，可接受）
    s.saved_focus = platform::capture_focus();
    s.items = store.recent(100).unwrap_or_default();
    s.selected = 0;
    s.query.clear();
    drop(store);
    let ov = o.clone();
    let task = gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(rect)),
            kind: WindowKind::PopUp, // Windows 上 = WS_EX_TOOLWINDOW | WS_EX_TOPMOST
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
            let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索…"));
            let enigo = Arc::new(Mutex::new(
                enigo::Enigo::new(&enigo::Settings::default()).ok(),
            ));
            cx.new(|_| OverlayRoot {
                overlay: ov.clone(),
                store: ov.lock().unwrap().store.clone(),
                search,
                enigo,
            })
        },
    );
    let ov = o.clone();
    cx.spawn(async move |_cx| {
        let mut s = ov.lock().unwrap();
        match task.await {
            Ok((handle, _)) => s.window = Some(handle),
            Err(_) => {}
        }
        s.opening = false; // 成功/失败都要复位，否则热键永久失效
    })
    .detach();
}

impl Render for OverlayRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        paste_bar::render(self, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_rect_is_fullwidth_top_aligned() {
        let display = Bounds {
            origin: point(px(0.), px(0.)),
            size: size(px(1440.), px(900.)),
        };
        let r: Bounds<Pixels> = overlay_rect(display, 140.0);
        assert_eq!(r.origin, point(px(0.), px(0.)));
        assert_eq!(r.size.width, px(1440.));
        assert_eq!(r.size.height, px(140.));
    }
}
