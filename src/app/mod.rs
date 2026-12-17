//! 应用装配：主窗口、后台剪贴板轮询、全局热键、托盘和事件桥。
//! 这里不放任何视图细节，方便以后接入第二个工具时继续扩展事件循环。

pub(crate) mod dev;
mod tray;

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{AppContext as _, Bounds, WindowBounds, WindowOptions, px, size};

use crate::clipboard;
use crate::overlay;
use crate::paste::actions::{NextCategory, PreviousCategory};
use crate::store::Store;
use crate::toolbox::Toolbox;
use crate::ui;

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
    let overlay = overlay::overlay_state(store.clone());

    gpui_kit::application()
        // 使用完整 Lucide 图标集：面板需要 Clipboard、Pin、Image、Link 等图标。
        .with_assets(gpui_kit::assets::AllAssets)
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
            let store_for_window = store.clone();
            let pause_for_window = pause.clone();
            let overlay_for_window = overlay.clone();
            let window_task = gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                        None,
                        size(px(720.), px(480.)),
                        cx,
                    ))),
                    titlebar: None, // 自定义头部负责拖拽
                    ..Default::default()
                },
                cx,
                move |_, cx| {
                    cx.new(|_| Toolbox::new(store_for_window, pause_for_window, overlay_for_window))
                },
            );

            let toolbox_window: Arc<Mutex<Option<gpui_kit::AnyWindowHandle>>> =
                Arc::new(Mutex::new(None));
            let toolbox_setup = toolbox_window.clone();
            let overlay_for_autostart = overlay.clone();
            cx.spawn(async move |cx| {
                if let Ok((handle, _)) = window_task.await {
                    *toolbox_setup.lock().unwrap() = Some(handle);
                    // 关窗 = 最小化：应用常驻，只有托盘「退出」才真正结束进程。
                    let _ = handle.update(cx, |_, window, cx| {
                        window.on_window_should_close(cx, |window, _cx| {
                            window.minimize_window();
                            false
                        });
                    });
                    // 开发/视觉验收辅助：没有系统级热键自动化时，可用环境变量让面板
                    // 在启动后自动打开；正常运行不会设置这个变量。
                    if dev::enabled("GPUI_TOOLBOX_OPEN_PANEL") {
                        cx.update(|cx| overlay::toggle(&overlay_for_autostart, cx));
                    }
                }
            })
            .detach();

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

            let toolbox_for_events = toolbox_window.clone();
            let store_for_events = store.clone();
            let overlay_for_events = overlay.clone();
            // 仅用于自动化视觉验收：没有真实前台焦点时，不因失焦立即关闭面板。
            let auto_close_on_blur = !dev::enabled("GPUI_TOOLBOX_DISABLE_AUTO_CLOSE");
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(100))
                        .await;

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
                                let handle = *toolbox_for_events.lock().unwrap();
                                if let Some(handle) = handle {
                                    cx.update(|cx| {
                                        let _ = handle
                                            .update(cx, |_, window, _| window.activate_window());
                                    });
                                }
                            }
                            "quit" => {
                                cx.update(|cx| cx.quit());
                            }
                            _ => {}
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

                    // 快捷窗口失焦自动关闭（点击桌面/其他应用、Alt+Tab 等）
                    if auto_close_on_blur {
                        let window = overlay_for_events.lock().unwrap().window;
                        if let Some(handle) = window {
                            let active = cx
                                .update(|cx| {
                                    handle.update(cx, |_, window, _| window.is_window_active())
                                })
                                .unwrap_or(false);
                            if !active {
                                cx.update(|cx| overlay::close(&overlay_for_events, cx));
                            }
                        }
                    }
                }
            })
            .detach();
        });
}
