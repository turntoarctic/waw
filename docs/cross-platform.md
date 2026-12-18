# Windows / macOS 兼容性

**结论：目前不是所有功能都已在 Windows 和 macOS 两个平台完成验收。** Windows 是当前已构建、真机运行并逐项验收的主平台；macOS 已把大部分逻辑写成共享实现，并补上了剪贴板回写与“来源应用”的 macOS 原生桥接，但本次修改不在 Mac 上编译/运行，仍需要一台 Mac 做最终验收。

## 共享的业务与界面

以下代码不依赖 Windows API，两个平台走同一套实现：

- GPUI 面板 UI、动画、主题、16px 圆角内容
- 剪贴板轮询（`arboard` 读取文本 / HTML / 图片）与去重
- 文本、富文本、链接、图片、颜色、邮箱、电话、路径、JSON 自动类型识别
- 搜索、自定义分类、拖拽移动、右键菜单、置顶、删除、分类级联删除
- 独立设置 popover、详情窗口（含可选中文本）
- 数据模型、SQLite 持久化与迁移（`pinned`、`source_app`、`categories`、`item_categories`）
- 快捷窗口布局与事件桥、全局热键（`global-hotkey`）、托盘（`tray-icon`）的 Rust 调用层

## 平台桥接

| 能力 | Windows | macOS |
| --- | --- | --- |
| 轮询读剪贴板 | `arboard`，已验收 | 共用 `arboard` 读取路径，待 Mac 实机验证 |
| 写回纯文本 | Win32 `CF_UNICODETEXT` | `arboard::Clipboard::set_text` |
| 写回富文本 / HTML | Win32 `CF_HTML` 信封 | `arboard::Clipboard::set_html(html, plain_text)` |
| 写回图片 | `arboard` 图片 | 共用 `arboard` 图片路径（已有代码，待 Mac 验证） |
| 来源应用识别 | `GetClipboardOwner` → 前台窗口 → 进程 exe 名（带友好名称映射） | `NSWorkspace.frontmostApplication` → `NSRunningApplication.localizedName`（无本地化名时用 `bundleIdentifier`） |
| 自身写回不识别为自己 | 比较窗口 PID 与当前进程，是则返回 `None` | 比较 `frontmostApplication` 与 `NSRunningApplication.currentApplication()`，是则返回 `None` |
| 圆角原生裁切 | `window_shape.rs` 用 `SetWindowRgn` | 非 Windows 分支为空操作；依赖透明窗口 + 根视图 `rounded(16px)`，待 Mac 视觉验证 |
| 窗口模糊背景 | 四个顶层窗口使用 GPUI `WindowBackgroundAppearance::Blurred` + `ThemeMode::Dark`；Windows 上因 DWM/accent 模糊在验收机未生效，`acrylic.rs` 用 `WS_EX_LAYERED` + `SetLayeredWindowAttributes(alpha=190)` 提供已验证的深色半透明兜底（无模糊） | GPUI 的 `Blurred` 在 macOS 实现为 `NSVisualEffectView`；窗口本身可透出与模糊，但未实机验证 |
| 应用图标 / 打包 | `build.rs` 用 `winresource` 嵌入 ICO | 未配置 `.app` 包、`Info.plist`、`.icns`；构建脚本的 Windows 资源块由 `cfg(target_os = "windows")` 跳过 |
| 全局 `Alt+V`、托盘、失焦自动隐藏 | 已验收 | 共用 GPUI / `global-hotkey` / `tray-icon` 代码，待 Mac 实机验证系统权限与前台焦点行为 |

Cargo 依赖也按平台拆开：`windows` 只在 `cfg(windows)` 下启用；macOS 额外使用 `objc2-app-kit 0.3.2` 的 `NSWorkspace` + `NSRunningApplication` 特性。GPUI / `gpui-kit` 本身在两个平台使用各自的平台后端。

## 来源应用识别的准确性

Windows 和 macOS 都没有“剪贴板历史里永久保存来源”的标准协议，因此来源都是捕获时尽力识别：

- Windows 优先 `GetClipboardOwner()` 的窗口，取不到再用 `GetForegroundWindow()`。对于普通前台应用的 Ctrl+C 通常能拿到 exe 名，并映射为 Chrome / Microsoft Edge / VS Code / 微信 / 记事本等友好名称。
- macOS 没有等价的 clipboard-owner 窗口 API，所以使用剪贴板发生变化后的最前台应用 `NSWorkspace.frontmostApplication()`。前台应用的 `localizedName` 通常比 exe 名更友好（例如系统语言下的“微信”“备忘录”）。
- 后台或延迟写入、快速切换前台窗口、提权/受限进程、剪贴板管理器代写等情况下，可能识别不到，或把实际写入剪贴板的应用当成来源。
- 自身写回（回车/双击复制）会返回 `None`；写入记录时用 `COALESCE(new_source, existing_source)`，不会清掉上一次已知来源。
- 旧库记录 `source_app` 为 `NULL`，只显示时间，不显示来源。

## macOS 仍需实机验收的事项

1. 用 macOS Rust 目标实际 `cargo check` / `cargo build`。本次只完成了 Windows 构建和测试。已安装 `x86_64-apple-darwin` 标准库并尝试主项目 `cargo check --target x86_64-apple-darwin`，但检查在依赖 `ring` 的 C 构建脚本处停止（当前 Windows 开发机没有可用的 macOS C 编译器 `cc`）；尚未进入主项目的类型检查，更未在 Mac 上链接或真机运行。为单独验证新增桥接，已用最小临时 crate 对 **同一份** `NSWorkspace`/`NSRunningApplication` 源码和 `arboard::Clipboard::set_html/set_text` 做 `cargo check --target x86_64-apple-darwin` 并通过；这不等于完整应用已通过 macOS 编译，完整 macOS 构建仍待 Mac 或交叉 C 工具链验收。
2. 在 Mac 上验证 `NSWorkspace.frontmostApplication` 在轮询线程中调用是否稳定，以及来源名是否正确（若需更严格可把来源捕获移到 App 主线程的事件桥）。
3. 验证设置/详情弹窗在 macOS 上的圆角、透明背景、`WindowBackgroundAppearance::Blurred`（NSVisualEffectView）、拖动、焦点与失焦关闭；macOS 的毛玻璃效果尚未实机验证。Windows 当前为半透明兜底，真模糊仍待解决。
4. 验证全局热键、托盘图标、`WindowKind::PopUp` 的顶层层级，以及是否需要在 macOS 设置 `LSUIElement` / accessory activation policy 来隐藏 Dock 图标（目前没有 `.app` 打包配置）。
5. 补齐 macOS 图标与打包（`Info.plist`、`icns`、签名/权限），再做发布。
