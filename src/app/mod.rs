//! 应用装配：主窗口、后台剪贴板轮询、全局热键、托盘和事件桥。
//! 这里不放任何视图细节，方便以后接入第二个工具时继续扩展事件循环。

pub(crate) mod dev;
mod tray;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
    AppContext as _, Bounds, QuitMode, WindowBackgroundAppearance, WindowBounds, WindowOptions, px,
    size,
};

use crate::clipboard;
use crate::overlay::{self, Overlay};
use crate::paste::actions::{NextCategory, PreviousCategory};
use crate::store::Store;
use crate::toolbox::Toolbox;
use crate::ui;

/// 工具箱窗口可能被关闭后由托盘重新打开，因此把“窗口句柄 + 正在创建”
/// 作为独立于窗口实体存活的主机状态。
#[derive(Default)]
struct ToolboxHost {
    window: Mutex<Option<gpui_kit::AnyWindowHandle>>,
    opening: AtomicBool,
    was_active: AtomicBool,
}

fn open_toolbox_window(
    host: &Arc<ToolboxHost>,
    store: Arc<Mutex<Store>>,
    pause: Arc<AtomicBool>,
    overlay: Arc<Mutex<Overlay>>,
    cx: &mut gpui_kit::App,
) {
    if host.window.lock().unwrap().is_some()
        || host.opening.swap(true, std::sync::atomic::Ordering::AcqRel)
    {
        return;
    }

    let store_for_window = store.clone();
    let pause_for_window = pause.clone();
    let overlay_for_window = overlay.clone();
    let overlay_for_autostart = overlay.clone();
    let window_task = gpui_kit::open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(760.), px(376.)),
                cx,
            ))),
            titlebar: None, // 顶部保留透明拖拽条，没有标题文字或窗口按钮
            window_background: WindowBackgroundAppearance::Transparent,
            is_resizable: false,
            is_minimizable: true,
            ..Default::default()
        },
        cx,
        move |_, cx| {
            let view =
                cx.new(|_| Toolbox::new(store_for_window, pause_for_window, overlay_for_window));
            view.update(cx, |this, cx| this.ensure_weather(cx));
            view
        },
    );

    let host_for_task = host.clone();
    cx.spawn(async move |cx| {
        let result = window_task.await;
        host_for_task
            .opening
            .store(false, std::sync::atomic::Ordering::Release);
        match result {
            Ok((handle, _)) => {
                host_for_task
                    .was_active
                    .store(false, std::sync::atomic::Ordering::Release);
                *host_for_task.window.lock().unwrap() = Some(handle);
                let _ = handle.update(cx, |_, window, _| {
                    crate::acrylic::apply(window);
                    crate::window_shape::apply_rounded(window, 16.);
                });
                let host_on_close = host_for_task.clone();
                // 关闭窗口时只清空句柄，让应用继续常驻系统托盘；
                // 托盘“打开工具箱”会通过 open_toolbox_window 重新创建窗口。
                let _ = handle.update(cx, move |_, window, cx| {
                    window.on_window_should_close(cx, move |_window, _cx| {
                        *host_on_close.window.lock().unwrap() = None;
                        host_on_close
                            .was_active
                            .store(false, std::sync::atomic::Ordering::Release);
                        true
                    });
                });
                // 开发/视觉验收辅助：没有系统级热键自动化时，可用环境变量让面板
                // 在启动后自动打开；正常运行不会设置这个变量。
                if dev::enabled("GPUI_TOOLBOX_OPEN_PANEL") {
                    cx.update(|cx| overlay::toggle(&overlay_for_autostart, cx));
                }
            }
            Err(error) => eprintln!("打开工具箱窗口失败: {error:?}"),
        }
    })
    .detach();
}

/// 托盘“打开工具箱”：窗口还在就还原并前置；已被关闭就重新创建。
fn show_toolbox_window(
    host: &Arc<ToolboxHost>,
    store: Arc<Mutex<Store>>,
    pause: Arc<AtomicBool>,
    overlay: Arc<Mutex<Overlay>>,
    cx: &mut gpui_kit::App,
) {
    let existing = *host.window.lock().unwrap();
    if let Some(handle) = existing {
        let still_alive = handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok();
        if still_alive {
            return;
        }
        *host.window.lock().unwrap() = None;
    }
    open_toolbox_window(host, store, pause, overlay, cx);
}

/// 数据目录默认在系统的应用数据目录下；环境变量仅用于开发/测试隔离数据，
/// 不影响正常启动。
fn data_dir() -> PathBuf {
    if let Some(custom) = std::env::var_os("GPUI_TOOLBOX_DATA_DIR") {
        return PathBuf::from(custom);
    }
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("gpui-toolbox")
}

pub fn run() {
    let data_dir = data_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    let store = Arc::new(Mutex::new(
        Store::open(&data_dir.join("toolbox.db")).expect("open toolbox database"),
    ));
    let pause = Arc::new(AtomicBool::new(false));
    let overlay = overlay::overlay_state(store.clone(), pause.clone());
    overlay.lock().unwrap().auto_close = !dev::enabled("GPUI_TOOLBOX_DISABLE_AUTO_CLOSE");

    gpui_kit::application()
        // 使用完整 Lucide 图标集：面板需要 Clipboard、Pin、Image、Link 等图标。
        .with_assets(gpui_kit::assets::AllAssets)
        // 关闭工具箱窗口只是隐藏，应用继续由托盘事件循环保活；只有托盘“退出”才真正结束。
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx| {
            gpui_kit::init(cx);
            // 输入框自带的同键位绑定优先级同样是 Input 深度；这里在 gpui init 之后
            // 追加「剪贴板面板 > 输入框」组合键，让 Ctrl+←/→ 改为切换分类而不是移动光标。
            cx.bind_keys([
                gpui_kit::KeyBinding::new(
                    "ctrl-left",
                    PreviousCategory,
                    Some("PastePanel > Input"),
                ),
                gpui_kit::KeyBinding::new("ctrl-right", NextCategory, Some("PastePanel > Input")),
            ]);
            Theme::change(ThemeMode::Light, None, cx);
            ui::theme::install_shared_input_accents(cx);

            // ===== 工具箱主窗口 =====
            let toolbox_host = Arc::new(ToolboxHost::default());
            show_toolbox_window(
                &toolbox_host,
                store.clone(),
                pause.clone(),
                overlay.clone(),
                cx,
            );

            // ===== 后台装配：轮询、热键、托盘、事件桥 =====
            let clipboard_rx = if dev::enabled("GPUI_TOOLBOX_DISABLE_POLLER") {
                // 仅用于可复现的视觉验收：不读取真实系统剪贴板，保持测试库稳定。
                let (_unused_tx, rx) = std::sync::mpsc::channel();
                rx
            } else {
                clipboard::spawn_poller(pause.clone())
            };
            let hotkey = global_hotkey::hotkey::HotKey::new(
                Some(global_hotkey::hotkey::Modifiers::ALT),
                global_hotkey::hotkey::Code::KeyV,
            );
            match global_hotkey::GlobalHotKeyManager::new() {
                Ok(manager) => match manager.register(hotkey) {
                    Ok(()) => std::mem::forget(manager), // manager 必须活到进程结束
                    Err(error) => eprintln!("注册全局热键失败: {error}"),
                },
                Err(error) => eprintln!("创建热键管理器失败: {error}"),
            }
            if let Err(error) = tray::setup_tray() {
                eprintln!("创建托盘失败: {error}");
            }

            let toolbox_for_events = toolbox_host.clone();
            let store_for_events = store.clone();
            let pause_for_events = pause.clone();
            let overlay_for_events = overlay.clone();
            let mut last_monitoring = !pause_for_events.load(Ordering::Relaxed);
            let toolbox_close_on_blur = !dev::enabled("GPUI_TOOLBOX_DISABLE_AUTO_CLOSE");
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(100))
                        .await;

                    // 右上角省略号：打开独立的透明 popover 窗口（可超出剪贴板窗口边界）。
                    let settings_requested = {
                        let mut shared = overlay_for_events.lock().unwrap();
                        let requested = shared.settings_requested && !shared.settings_opening;
                        shared.settings_requested = false;
                        requested
                    };
                    if settings_requested {
                        cx.update(|cx| overlay::toggle_settings_popup(&overlay_for_events, cx));
                    }
                    let detail_requested =
                        overlay_for_events.lock().unwrap().detail_requested.take();
                    if let Some(item_id) = detail_requested {
                        cx.update(|cx| {
                            overlay::open_detail_window(&overlay_for_events, item_id, cx)
                        });
                    }
                    let (settings_window, settings_was_active) = {
                        let shared = overlay_for_events.lock().unwrap();
                        (shared.settings_window, shared.settings_active)
                    };
                    if let Some(handle) = settings_window {
                        let active = cx
                            .update(|cx| {
                                handle.update(cx, |_, window, _| window.is_window_active())
                            })
                            .unwrap_or(false);
                        if active {
                            overlay_for_events.lock().unwrap().settings_active = true;
                        } else if settings_was_active {
                            cx.update(|cx| overlay::close_settings_popup(&overlay_for_events, cx));
                        }
                    }
                    // 详情是独立窗口：它拿到焦点时暂停剪贴板失焦关闭；失去焦点就收起并回到剪贴板。
                    let (detail_window, detail_was_active) = {
                        let shared = overlay_for_events.lock().unwrap();
                        (shared.detail_window, shared.detail_active)
                    };
                    if let Some(handle) = detail_window {
                        let active = cx
                            .update(|cx| {
                                handle.update(cx, |_, window, _| window.is_window_active())
                            })
                            .unwrap_or(false);
                        if active {
                            overlay_for_events.lock().unwrap().detail_active = true;
                        } else if detail_was_active {
                            cx.update(|cx| overlay::close_detail_window(&overlay_for_events, cx));
                        }
                    }

                    // 剪贴板设置 popover 或工具箱卡片切换监听时，让两个窗口及时同步。
                    let monitoring_now = !pause_for_events.load(Ordering::Relaxed);
                    if monitoring_now != last_monitoring {
                        last_monitoring = monitoring_now;
                        let window = *toolbox_for_events.window.lock().unwrap();
                        if let Some(handle) = window {
                            cx.update(|cx| {
                                let _ = handle.update(cx, |_, window, _| window.refresh());
                            });
                        }
                        let overlay_window = overlay_for_events.lock().unwrap().window;
                        if let Some(handle) = overlay_window {
                            cx.update(|cx| {
                                let _ = handle.update(cx, |_, window, _| window.refresh());
                            });
                        }
                    }

                    // 工具箱主面板：拿到过焦点后一旦失去焦点就关闭，由托盘双击或菜单重新唤出。
                    if toolbox_close_on_blur {
                        let window = *toolbox_for_events.window.lock().unwrap();
                        if let Some(handle) = window {
                            let active = cx
                                .update(|cx| {
                                    handle.update(cx, |_, window, _| window.is_window_active())
                                })
                                .unwrap_or(false);
                            if active {
                                toolbox_for_events.was_active.store(true, Ordering::Release);
                            } else if toolbox_for_events.was_active.load(Ordering::Acquire) {
                                toolbox_for_events
                                    .was_active
                                    .store(false, Ordering::Release);
                                *toolbox_for_events.window.lock().unwrap() = None;
                                cx.update(|cx| {
                                    let _ = handle.update(cx, |_, window, _| {
                                        window.remove_window();
                                    });
                                });
                            }
                        }
                    }

                    // 全局热键：Alt+V 切换剪贴板面板
                    while let Ok(event) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
                        if event.id() == hotkey.id()
                            && event.state() == global_hotkey::HotKeyState::Pressed
                        {
                            cx.update(|cx| {
                                // 捕获前台窗口由 overlay::open 负责（含工具箱按钮路径）。
                                overlay::toggle(&overlay_for_events, cx);
                            });
                        }
                    }

                    // 托盘菜单
                    while let Ok(event) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                        match event.id.0.as_str() {
                            "open-toolbox" => {
                                cx.update(|cx| {
                                    show_toolbox_window(
                                        &toolbox_for_events,
                                        store_for_events.clone(),
                                        pause_for_events.clone(),
                                        overlay_for_events.clone(),
                                        cx,
                                    );
                                });
                            }
                            "quit" => {
                                cx.update(|cx| cx.quit());
                            }
                            _ => {}
                        }
                    }

                    // 双击系统托盘图标：唤出工具箱（已最小化则还原，已关闭则重建）。
                    while let Ok(event) = tray_icon::TrayIconEvent::receiver().try_recv() {
                        if let tray_icon::TrayIconEvent::DoubleClick {
                            button: tray_icon::MouseButton::Left,
                            ..
                        } = event
                        {
                            cx.update(|cx| {
                                show_toolbox_window(
                                    &toolbox_for_events,
                                    store_for_events.clone(),
                                    pause_for_events.clone(),
                                    overlay_for_events.clone(),
                                    cx,
                                );
                            });
                        }
                    }

                    // 新剪贴板内容 → 去重落盘 → 面板即时刷新
                    while let Ok(new_clip) = clipboard_rx.try_recv() {
                        let item = store_for_events
                            .lock()
                            .unwrap()
                            .upsert(&new_clip)
                            .ok()
                            .flatten();
                        let Some(item) = item else {
                            continue;
                        };
                        let window = {
                            let mut shared = overlay_for_events.lock().unwrap();
                            shared.paste.apply_new(item);
                            shared.window
                        };
                        if let Some(handle) = window {
                            cx.update(|cx| {
                                let _ = handle.update(cx, |_, window, _| window.refresh());
                            });
                        }
                    }

                    // 快捷窗口失焦自动关闭（点击桌面/其他应用、Alt+Tab 等），可在设置 popover 中关闭。
                    let auto_close_on_blur = overlay_for_events.lock().unwrap().auto_close;
                    let (settings_window, settings_opening, detail_window, detail_opening) = {
                        let shared = overlay_for_events.lock().unwrap();
                        (
                            shared.settings_window,
                            shared.settings_opening,
                            shared.detail_window,
                            shared.detail_opening,
                        )
                    };
                    if auto_close_on_blur
                        && settings_window.is_none()
                        && !settings_opening
                        && detail_window.is_none()
                        && !detail_opening
                    {
                        let window = overlay_for_events.lock().unwrap().window;
                        if let Some(handle) = window {
                            let active = cx
                                .update(|cx| {
                                    handle.update(cx, |_, window, _| window.is_window_active())
                                })
                                .unwrap_or(false);
                            if active {
                                overlay_for_events.lock().unwrap().was_active = true;
                            } else if overlay_for_events.lock().unwrap().was_active {
                                cx.update(|cx| overlay::close(&overlay_for_events, cx));
                            } else {
                                // 刚创建时系统可能还没把前台焦点交给我们；
                                // 继续请求激活，等它真正激活过一次再启用失焦关闭。
                                cx.update(|cx| {
                                    let _ =
                                        handle.update(cx, |_, window, _| window.activate_window());
                                });
                            }
                        }
                    }
                }
            })
            .detach();
        });
}
