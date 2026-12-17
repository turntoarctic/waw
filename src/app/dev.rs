//! 仅调试构建启用的自动化验收开关。
//!
//! 作用是把「UI 自动化截图」和真实用户路径隔离开：发布构建永远返回 false，
//! 正常启动不会因为环境变量而关闭轮询、失焦隐藏或把工具浮窗换成普通窗口。

pub fn enabled(name: &str) -> bool {
    cfg!(debug_assertions) && std::env::var_os(name).is_some()
}
