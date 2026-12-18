fn main() {
    println!("cargo:rerun-if-changed=icon.png");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    // Windows 任务栏、Alt+Tab 与资源管理器使用 exe 内嵌的图标资源。
    // gpui 的 Windows 平台启动时会加载模块里的第一个图标资源作为窗口图标；
    // 把根目录 icon.png 生成的 icon.ico 按资源 ID 1 编入即可全局生效。
    #[cfg(target_os = "windows")]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icon.ico");
        resource.set("ProductName", "工具箱");
        resource.set("FileDescription", "桌面工具箱");
        resource.set("OriginalFilename", "gpui-hello.exe");
        resource
            .compile()
            .expect("compile the Windows icon resource");
    }
}
