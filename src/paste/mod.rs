//! 剪贴板快捷窗口（Paste 式交互）。
//!
//! `model` 负责纯状态与筛选，`actions` 负责任何会写 Store / 系统剪贴板的操作，
//! `view` 只做布局编排，视觉组件都在 `components/` 下。

pub mod actions;
pub mod components;
pub mod layout;
pub mod model;
pub mod thumbs;
pub mod view;

use std::sync::{Arc, Mutex};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, FocusHandle, IntoElement, Render,
    ScrollHandle, SharedString, Subscription, Window,
};

use crate::overlay::Overlay;
use crate::store::Store;

pub use model::{ClipKind, PasteState};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
}

/// 面板内的短暂反馈（复制成功、写入失败等），显示在卡片区底部居中。
#[derive(Clone)]
pub struct Toast {
    pub text: SharedString,
    pub kind: ToastKind,
}

#[derive(Clone, Copy)]
pub struct CardMenu {
    pub item_id: i64,
    pub x: f32,
    pub y: f32,
    pub show_move: bool,
}

#[derive(Clone, Copy)]
pub struct ColorPickerState {
    pub category_id: i64,
    pub x: f32,
    pub y: f32,
}

/// 剪贴板窗口的根视图。所有快捷键都在根节点 capture 阶段先处理，
/// 所以搜索框聚焦时方向键、Ctrl+数字、Ctrl+P 仍然有效。
pub struct PasteRoot {
    pub overlay: Arc<Mutex<Overlay>>,
    pub store: Arc<Mutex<Store>>,
    pub search: Entity<InputState>,
    pub category_input: Entity<InputState>,
    pub draft_category_id: Option<i64>,
    pub category_scroll: ScrollHandle,
    pub card_menu: Option<CardMenu>,
    pub menu_scroll: ScrollHandle,
    pub color_picker: Option<ColorPickerState>,
    pub detail_item: Option<i64>,
    pub detail_scroll: ScrollHandle,
    pub window_handle: AnyWindowHandle,
    pub enigo: Arc<Mutex<Option<enigo::Enigo>>>,
    pub scroll: ScrollHandle,
    pub focus_handle: FocusHandle,
    pub toast: Option<Toast>,
    toast_epoch: u64,
    _search_subscription: Subscription,
    _category_subscription: Subscription,
}

impl PasteRoot {
    /// 切换选中项/筛选时清掉旧提示；下一次复制会重新计时。
    pub fn clear_toast(&mut self) {
        if self.toast.take().is_some() {
            self.toast_epoch = self.toast_epoch.wrapping_add(1);
        }
    }

    pub fn show_toast(
        &mut self,
        kind: ToastKind,
        text: impl Into<SharedString>,
        cx: &mut Context<PasteRoot>,
    ) {
        self.toast_epoch = self.toast_epoch.wrapping_add(1);
        let epoch = self.toast_epoch;
        self.toast = Some(Toast {
            text: text.into(),
            kind,
        });
        cx.notify();

        let delay = match kind {
            ToastKind::Success => 1600,
            ToastKind::Error => 3000,
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(delay))
                .await;
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if this.toast_epoch == epoch && this.toast.is_some() {
                        this.toast = None;
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }
}

/// 由 `overlay::open` 的窗口构造闭包调用。
pub fn create_root(
    overlay: Arc<Mutex<Overlay>>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<PasteRoot> {
    crate::acrylic::apply(window);
    crate::window_shape::apply_rounded(window, crate::paste::layout::PANEL_RADIUS);
    let store = overlay.lock().unwrap().store.clone();
    let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索剪贴板…"));
    let category_input = cx.new(|cx| InputState::new(window, cx).placeholder("分类名称"));
    let window_handle = window.window_handle();
    let enigo = Arc::new(Mutex::new(
        enigo::Enigo::new(&enigo::Settings::default()).ok(),
    ));
    let scroll = ScrollHandle::new();

    let overlay_for_new = overlay.clone();
    let store_for_new = store.clone();
    let search_for_new = search.clone();
    let category_input_for_new = category_input.clone();
    let enigo_for_new = enigo.clone();
    let scroll_for_new = scroll.clone();
    let entity = cx.new(move |cx| {
        let overlay_for_sub = overlay_for_new.clone();
        let scroll_for_sub = scroll_for_new.clone();
        let subscription = cx.subscribe(
            &search_for_new,
            move |this: &mut PasteRoot, state, event: &InputEvent, cx| {
                match event {
                    InputEvent::Change => {
                        let query = state.read(cx).value().to_string();
                        let changed = {
                            let mut shared = overlay_for_sub.lock().unwrap();
                            let changed = shared.paste.query != query;
                            if changed {
                                shared.paste.set_query(query);
                                scroll_for_sub.scroll_to_item(0);
                            }
                            changed
                        };
                        if changed {
                            this.clear_toast();
                            cx.notify();
                        }
                    }
                    // 搜索框获得/失去焦点会切换顶部 bar 的「完整分类」/「展开搜索」
                    // 两种布局，因此 Focus/Blur 也需要重绘。
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                    _ => {}
                }
            },
        );
        let category_subscription = cx.subscribe(
            &category_input_for_new,
            move |this: &mut PasteRoot, state: Entity<InputState>, event: &InputEvent, cx| {
                match event {
                    InputEvent::Change if this.draft_category_id.is_some() => cx.notify(),
                    InputEvent::PressEnter { .. } | InputEvent::Blur
                        if this.draft_category_id.is_some()
                            && (matches!(event, InputEvent::PressEnter { .. })
                                || this.color_picker.is_none()) =>
                    {
                        let name = state.read(cx).value().to_string();
                        let was_enter = matches!(event, InputEvent::PressEnter { .. });
                        actions::commit_category_rename(this, &name, cx);
                        if was_enter {
                            let window_handle = this.window_handle;
                            let focus_handle = this.focus_handle.clone();
                            let _ = cx.update_window(window_handle, move |_, window, app| {
                                window.focus(&focus_handle, app);
                            });
                        }
                    }
                    _ => {}
                }
            },
        );
        PasteRoot {
            overlay: overlay_for_new,
            store: store_for_new,
            search: search_for_new,
            category_input: category_input_for_new,
            draft_category_id: None,
            category_scroll: ScrollHandle::new(),
            card_menu: None,
            menu_scroll: ScrollHandle::new(),
            color_picker: None,
            detail_item: None,
            detail_scroll: ScrollHandle::new(),
            window_handle,
            enigo: enigo_for_new,
            scroll: scroll_for_new,
            focus_handle: cx.focus_handle(),
            toast: None,
            toast_epoch: 0,
            _search_subscription: subscription,
            _category_subscription: category_subscription,
        }
    });

    let focus_handle = entity.read(cx).focus_handle.clone();
    window.focus(&focus_handle, cx);
    entity
}

impl Render for PasteRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        view::render(self, window, cx)
    }
}
