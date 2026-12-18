#![recursion_limit = "512"]
//! 桌面工具箱入口。
//!
//! 模块划分：
//! - `app/`：进程级装配与事件桥
//! - `clipboard.rs` / `store.rs`：剪贴板采集与持久化
//! - `overlay.rs`：置顶快捷窗口的窗口生命周期
//! - `paste/`：剪贴板面板的状态、动作、布局和可复用组件
//! - `toolbox.rs`：工具箱主窗口
//! - `ui/`：应用共享的视觉令牌与小组件
//! - `platform.rs`：操作系统薄封装

mod acrylic;
mod app;
mod clipboard;
mod overlay;
mod paste;
mod platform;
mod store;
mod toolbox;
mod ui;
mod weather;
mod window_shape;

fn main() {
    app::run();
}
