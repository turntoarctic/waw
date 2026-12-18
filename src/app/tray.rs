//! 系统托盘常驻菜单：打开工具箱 / 退出。

pub fn setup_tray() -> anyhow::Result<()> {
    use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};

    let menu = Menu::new();
    menu.append(&MenuItem::with_id("open-toolbox", "打开工具箱", true, None))?;
    menu.append(&PredefinedMenuItem::separator())?;
    menu.append(&MenuItem::with_id("quit", "退出", true, None))?;

    let icon = load_tray_icon()?;
    let tray = tray_icon::TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("工具箱")
        .with_icon(icon)
        .with_menu_on_left_click(false)
        .build()?;
    std::mem::forget(tray); // TrayIcon 必须活到进程结束
    Ok(())
}

/// 托盘图标与 exe/窗口图标同源：都来自仓库根目录的 `icon.png`。
/// 这里在编译期嵌入 PNG，运行时缩成托盘常用的 32×32 RGBA。
fn load_tray_icon() -> anyhow::Result<tray_icon::Icon> {
    use anyhow::Context as _;

    let source = image::load_from_memory(include_bytes!("../../icon.png"))
        .context("解码应用图标 icon.png 失败")?
        .to_rgba8();
    let resized = image::imageops::resize(&source, 32, 32, image::imageops::FilterType::Lanczos3);
    tray_icon::Icon::from_rgba(resized.into_raw(), 32, 32).context("创建托盘图标失败")
}
