#![recursion_limit = "512"]

mod clipboard;
mod overlay;
mod paste_bar;
mod platform;
mod store;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gpui_kit::component::button::Button;
use gpui_kit::component::label::Label;
use gpui_kit::component::switch::Switch;
use gpui_kit::component::{ActiveTheme, Theme, ThemeMode, TitleBar};
use gpui_kit::{
    div, hsla, px, rgba, AppContext, Context, Hsla, IntoElement, InteractiveElement, ParentElement,
    Pixels, Render, Styled, Window,
};

use crate::overlay::{overlay_state, Overlay};
use crate::store::Store;

/// 工具箱主窗口：工具列表 + 各工具设置
struct Toolbox {
    store: Arc<Mutex<Store>>,
    pause: Arc<AtomicBool>,
    overlay: Arc<Mutex<Overlay>>,
}

impl Toolbox {
    fn monitoring(&self) -> bool {
        !self.pause.load(Ordering::Relaxed)
    }
}

fn tool_card(name: &str, status: &str, bg: Hsla, fg: Hsla) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .w(px(150.))
        .p_3()
        .rounded(px(10.))
        .bg(bg)
        .text_color(fg)
        .child(Label::new(name.to_string()))
        .child(Label::new(status.to_string()))
}

impl Render for Toolbox {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let monitoring = self.monitoring();
        let c = cx.theme().colors;
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.background)
            .text_color(c.foreground)
            .child(TitleBar::new().child(Label::new("工具箱")))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(Label::new("工具"))
                    .child(
                        div().flex().flex_row().gap_3().child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(
                                    tool_card(
                                        "剪贴板",
                                        if monitoring { "监听中" } else { "已暂停" },
                                        c.secondary,
                                        c.foreground,
                                    ),
                                )
                                .child(
                                    Button::new("open-panel")
                                        .label("打开面板")
                                        .on_click(cx.listener(|this, _ev, _window, cx| {
                                            overlay::toggle(&this.overlay, cx);
                                        })),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_3()
                            .child(tool_card(
                                "截图",
                                "开发中",
                                hsla(0., 0., 0.93, 0.7),
                                hsla(0., 0., 0.55, 1.),
                            ))
                            .child(tool_card(
                                "OCR",
                                "开发中",
                                hsla(0., 0., 0.93, 0.7),
                                hsla(0., 0., 0.55, 1.),
                            ))
                            .child(tool_card(
                                "密码管理",
                                "开发中",
                                hsla(0., 0., 0.93, 0.7),
                                hsla(0., 0., 0.55, 1.),
                            )),
                    )
                    // 剪贴板设置
                    .child(Label::new("剪贴板设置"))
                    .child(
                        Switch::new("toggle-monitor")
                            .label(if monitoring { "监听剪贴板（开）" } else { "监听剪贴板（关）" })
                            .checked(monitoring)
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                let paused = !this.monitoring();
                                this.pause.store(paused, Ordering::Relaxed);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("clear-history")
                            .label("清空历史")
                            .on_click(cx.listener(|this, _ev, _window, cx| {
                                let _ = this.store.lock().unwrap().clear();
                                this.overlay.lock().unwrap().items.clear();
                                cx.notify();
                            })),
                    ),
            )
    }
}

fn main() {
    let data_dir = dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("gpui-toolbox");
    let _ = std::fs::create_dir_all(&data_dir);
    let store = Arc::new(Mutex::new(Store::open(&data_dir.join("toolbox.db")).expect("open db")));
    let pause = Arc::new(AtomicBool::new(false));
    let overlay = overlay_state(store.clone());

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            // 整体亮色主题（用户指定）
            Theme::change(ThemeMode::Light, None, cx);
            // 窗口闭包与事件桥各持一份（move 闭包会移走原值）
            let store_w = store.clone();
            let pause_w = pause.clone();
            let overlay_w = overlay.clone();
            let store_b = store.clone();
            let overlay_b = overlay.clone();
            let task = gpui_kit::open_window(
                gpui_kit::WindowOptions {
                    window_bounds: Some(gpui_kit::WindowBounds::Windowed(
                        gpui_kit::Bounds::centered(None, gpui_kit::size(px(720.), px(480.)), cx),
                    )),
                    titlebar: Some(gpui_kit::TitlebarOptions {
                        title: Some("工具箱".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                move |_, cx| {
                    cx.new(|_| Toolbox {
                        store: store_w,
                        pause: pause_w,
                        overlay: overlay_w,
                    })
                },
            );
            let toolbox_win: Arc<Mutex<Option<gpui_kit::AnyWindowHandle>>> =
                Arc::new(Mutex::new(None));
            let tw_setup = toolbox_win.clone();
            cx.spawn(async move |cx| {
                if let Ok((handle, _)) = task.await {
                    // 关窗 = 最小化：应用常驻（托盘退出才是真退出）
                    *tw_setup.lock().unwrap() = Some(handle);
                    let _ = handle.update(cx, |_, window, cx| {
                        window.on_window_should_close(cx, |window, _cx| {
                            window.minimize_window();
                            false
                        });
                    });
                }
            })
            .detach();

            // ===== 后台装配：轮询、热键、托盘、事件桥 =====
            let rx = clipboard::spawn_poller(pause.clone());
            let hotkey = global_hotkey::hotkey::HotKey::new(
                Some(global_hotkey::hotkey::Modifiers::ALT),
                global_hotkey::hotkey::Code::KeyV,
            );
            match global_hotkey::GlobalHotKeyManager::new() {
                Ok(m) => match m.register(hotkey) {
                    Ok(()) => std::mem::forget(m), // manager 必须活到进程结束
                    Err(e) => eprintln!("注册全局热键失败: {e}"),
                },
                Err(e) => eprintln!("创建热键管理器失败: {e}"),
            }
            if let Err(e) = setup_tray() {
                eprintln!("创建托盘失败: {e}");
            }

            let tw = toolbox_win.clone();
            let store = store_b;
            let overlay2 = overlay_b;
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(100))
                        .await;
                    // 全局热键
                    while let Ok(ev) = global_hotkey::GlobalHotKeyEvent::receiver().try_recv() {
                        if ev.id() == hotkey.id()
                            && ev.state() == global_hotkey::HotKeyState::Pressed
                        {
                            let _ = cx.update(|cx| {
                                let is_open = overlay2.lock().unwrap().window.is_some();
                                if !is_open {
                                    overlay2.lock().unwrap().saved_focus =
                                        platform::capture_focus();
                                }
                                overlay::toggle(&overlay2, cx);
                            });
                        }
                    }
                    // 托盘菜单
                    while let Ok(ev) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                        match ev.id.0.as_str() {
                            "open-toolbox" => {
                                let h = tw.lock().unwrap().clone();
                                if let Some(h) = h {
                                    let _ = cx.update(|cx| {
                                        let _ = h.update(cx, |_, window, _| {
                                            window.activate_window()
                                        });
                                    });
                                }
                            }
                            "quit" => {
                                let _ = cx.update(|cx| cx.quit());
                            }
                            _ => {}
                        }
                    }
                    // 新剪贴板内容 → 去重落盘 → 面板即时刷新
                    loop {
                        match rx.try_recv() {
                            Ok(nc) => {
                                let _ = cx.update(|cx| {
                                    let item = match store.lock().unwrap().upsert(&nc) {
                                        Ok(Some(i)) => i,
                                        _ => return,
                                    };
                                    let mut o = overlay2.lock().unwrap();
                                    if o.window.is_some() {
                                        o.items.retain(|it| it.id != item.id);
                                        o.items.insert(0, item);
                                        if let Some(h) = o.window {
                                            let _ =
                                                h.update(cx, |_, window, _| window.refresh());
                                        }
                                    }
                                });
                            }
                            Err(_) => break,
                        }
                    }
                    // 快捷条失焦自动关闭
                    let win = overlay2.lock().unwrap().window.clone();
                    if let Some(h) = win {
                        let active = cx
                            .update(|cx| h.update(cx, |_, window, _| window.is_window_active()))
                            .unwrap_or(false);
                        if !active {
                            let _ = cx.update(|cx| overlay::close(&overlay2, cx));
                        }
                    }
                }
            })
            .detach();
        });
}

fn setup_tray() -> anyhow::Result<()> {
    use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
    let menu = Menu::new();
    menu.append(&MenuItem::with_id("open-toolbox", "打开工具箱", true, None))?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&MenuItem::with_id("quit", "退出", true, None))?;
    let icon = tray_icon::Icon::from_rgba(vec![0x4A, 0x9E, 0xFF, 0xFF].repeat(32 * 32), 32, 32)?;
    let _tray = tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("工具箱")
        .with_icon(icon)
        .with_menu_on_left_click(false)
        .build()?;
    std::mem::forget(_tray); // TrayIcon 必须活到进程结束
    Ok(())
}
