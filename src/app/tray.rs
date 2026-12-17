//! 系统托盘常驻菜单：打开工具箱 / 退出。

pub fn setup_tray() -> anyhow::Result<()> {
    use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};

    let menu = Menu::new();
    menu.append(&MenuItem::with_id("open-toolbox", "打开工具箱", true, None))?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&MenuItem::with_id("quit", "退出", true, None))?;

    // 先用纯色 32×32 图标占位，后续可以在资源目录替换成产品图标。
    let icon = tray_icon::Icon::from_rgba([0x4A, 0x9E, 0xFF, 0xFF].repeat(32 * 32), 32, 32)?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("工具箱")
        .with_icon(icon)
        .with_menu_on_left_click(false)
        .build()?;
    std::mem::forget(tray); // TrayIcon 必须活到进程结束
    Ok(())
}
