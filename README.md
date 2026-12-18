# Desktop Toolbox · 桌面工具箱

**A keyboard-friendly, local-first clipboard manager and desktop widget board, built with Rust and GPUI.**

**用 Rust 与 GPUI 构建的、键盘友好的本地优先剪贴板管理器与桌面小组件看板。**

[中文](#中文) · [English](#english) · [文档站 / Docs](https://turntoarctic.github.io/waw/) · [Releases](https://github.com/turntoarctic/waw/releases) · [Nightly](https://github.com/turntoarctic/waw/releases/tag/nightly)

![桌面工具箱剪贴板面板](docs/screenshots/clipboard-overlay-main.png)

---

## 中文

### 这是什么

桌面工具箱把两件日常小事放在一起：一个按 `Alt+V` 就出现的剪贴板管理器，以及一个紧凑的小组件看板（天气、剪贴板统计，以及仍标注为占位的 OCR、密码管理和截图入口）。

它完全在本地处理剪贴板历史：捕获到的文本、富文本 / HTML、链接和 PNG 图片保存在本机 SQLite 数据库。没有账号，也没有云端历史。

### 主要功能

- **捕获与去重**：后台监听剪贴板，支持纯文本、富文本 / HTML、链接、PNG 图片，重复内容合并更新时间。
- **自动类型识别**：颜色、邮箱、电话、Windows / Unix 路径和 JSON 会显示对应的类型名、图标和配色；普通句子里出现这些片段不会误判。
- **来源应用**：卡片头部在时间后显示识别到的来源（如「刚刚 · Chrome」），详情窗口显示「来自 Chrome」。两端都只能尽力识别，后台/延迟写入时可能缺失或不准确。
- **搜索与分类**：输入即搜索；最多 12 种圆点颜色的自定义分类；「剪贴板」是未分类收件箱；支持拖拽移动、右键移动、级联删除分类及其中条目。
- **键盘操作**：方向键选卡、`Enter` 复制、`Ctrl+Enter` 打开独立详情窗口、`Ctrl+P` 置顶、`Ctrl+D` 删除。搜索框聚焦时输入和编辑按键优先。
- **独立详情窗口**：完整文本可滚动、可选中，支持 `Ctrl+C` 复制选中内容；也显示图片、类型、相对时间、来源、字符数或图片尺寸。
- **设置 popover**：启动监听、失焦自动隐藏、回车复制后关闭窗口、清空历史和分类管理。
- **小组件看板**：五天 Open-Meteo 天气（北京，点击刷新，30 分钟内存缓存）、剪贴板条数统计及监听状态；其余三个工具明确标为「开发中」。
- **桌面集成**：全局 `Alt+V`、系统托盘、独立的设置与详情顶层窗口、16px 圆角。
- **持久化**：SQLite 数据库自动迁移旧版结构（`pinned`、`source_app` 和分类表）。

### 下载与安装

从 [GitHub Releases](https://github.com/turntoarctic/waw/releases) 下载：

| 平台 | 发布文件 | 状态 |
| --- | --- | --- |
| Windows x64 | `gpui-hello-windows-x86_64.zip`（解压后运行 `gpui-hello.exe`） | 已验证主平台（Windows 11 24H2） |
| macOS arm64 | `gpui-hello-macos-arm64.tar.gz`（解压后运行 `gpui-hello`） | 共享源码与原生桥接已实现，尚未在 Mac 实机完整验收 |

- **Nightly**：每次推送到 `master`，Release 工作流会刷新名为 [`nightly`](https://github.com/turntoarctic/waw/releases/tag/nightly) 的预发布资产。
- **版本发布**：推送 `v*` 标签，例如：
  ```bash
  git tag v0.1.0
  git push origin v0.1.0
  ```
- 每个 Release 都附带 `SHA256SUMS.txt`。构建目前未签名，Windows SmartScreen 或 macOS Gatekeeper 可能提示未知开发者。

### 快捷键

| 操作 | 按键 |
| --- | --- |
| 唤出 / 收起剪贴板面板 | `Alt+V` |
| 逐条选择（搜索框未聚焦） | `←` / `→`，`Home` / `End` 首尾 |
| 切换分类 | `Ctrl+←` / `Ctrl+→` |
| 直选第 1–9 项 | `Ctrl+1..9` |
| 复制当前项并写回剪贴板 | `Enter` 或双击卡片 |
| 打开详情窗口 | `Ctrl+Enter` |
| 置顶 / 取消置顶 | `Ctrl+P` |
| 删除当前项 | `Ctrl+D` |
| 展开搜索 | 点击搜索图标或直接输入字符；`Esc` 逐级清空 / 收起 / 关闭 |

### 从源码运行

需要稳定版 Rust 工具链与对应平台的 C/C++ 构建环境（Windows：MSVC Build Tools；macOS：Xcode Command Line Tools）。

```bash
git clone https://github.com/turntoarctic/waw.git
cd waw
cargo run
```

开发与验证命令：

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets
cargo build
```

本地打包（Windows PowerShell / macOS bash）：

```powershell
./scripts/package-windows.ps1
```

```bash
./scripts/package-macos.sh
```

数据默认保存在系统应用数据目录的 `gpui-toolbox/toolbox.db`。开发时可设置 `GPUI_TOOLBOX_DATA_DIR` 指向隔离目录，避免读写真实剪贴板历史。`src/app/dev.rs` 中的调试开关仅在 debug 构建生效。

### 自动构建与发布

`.github/workflows/release.yml` 在以下时机自动打包：

- **推送到 `master`**：构建 Windows 与 macOS 资产，创建或更新 `nightly` 预发布；
- **推送 `v*` 标签**：创建或更新正式 Release，并自动生成发布说明；
- **手动触发**：Actions 页面的 `workflow_dispatch`。

每个平台的 job 在原生 runner 上执行 `cargo build --release --locked`，再调用 `scripts/package-windows.ps1` 或 `scripts/package-macos.sh` 产出压缩包。发布 job 汇总资产并生成、上传 `SHA256SUMS.txt`。该流程需要仓库的 Actions 允许 `GITHUB_TOKEN` 写入内容（workflow 已声明 `contents: write`）。

### 文档站

GitHub Pages 站点源码位于 [`docs/`](docs/index.html)，由 `.github/workflows/pages.yml` 在推送到 `master` 时自动部署：

**<https://turntoarctic.github.io/waw/>**

站点包含中英切换、功能与截图、快捷键、下载说明、平台支持和开发/发布流程。更深入的设计文档：

- [Paste 式剪贴板面板改版说明（中文）](docs/clipboard-paste-redesign.md)
- [Windows / macOS 兼容性（中文）](docs/cross-platform.md)

> 首次部署需要在仓库 `Settings → Pages → Build and deployment` 把 Source 设为 **GitHub Actions**，然后重新运行 `Deploy docs to GitHub Pages`。`GITHUB_TOKEN` 没有权限首次创建 Pages 站点，所以这一步需要仓库管理员在网页上启用一次。

### 跨平台状态与已知限制

- **Windows 是当前已验证主平台**：Windows 11 24H2，`cargo test`、clippy、格式化和构建均通过。
- **macOS**：共享版 UI、SQLite、轮询逻辑以及原生剪贴板写回/来源识别代码已实现；这台 Windows 开发机无法完成 macOS 的完整编译与实机验证，详见 [跨平台矩阵](docs/cross-platform.md)。Release 中会提供 macOS arm64 资产，但属于实验性、未签名。
- **背景**：当前稳定版本是浅灰色主面板，搭配白色设置窗口、详情窗口、右键菜单和卡片正文；卡片头部保留彩色，文字为深色。系统亚克力模糊与只透背景的透明窗口方案在这台 Windows 机器上未能可靠工作，已回退；macOS vibrancy 尚未验证。
- **来源识别不是精确协议**：两端都是尽力而为，无法保证所有应用与输入方式都能识别。

### 项目结构

```text
src/                       Rust 应用源码
  app/                     应用装配、托盘、热键、事件桥
  paste/                   剪贴板面板：布局、状态、动作、卡片与浮层组件
  toolbox.rs               桌面小组件看板
  clipboard.rs             剪贴板采样与类型识别
  store.rs                 SQLite 持久化与迁移
  platform.rs              Windows / macOS 原生桥接
  ui/theme.rs              浅灰背景与白色表面主题令牌
docs/                      GitHub Pages 静态站点与截图
scripts/                   发布打包脚本
.github/workflows/         Release 与 Pages 工作流
```

---

## English

### What is it

Desktop Toolbox combines two everyday tools: a clipboard manager that appears with `Alt+V`, and a compact widget board (five-day weather, clipboard stats, plus OCR, password manager and screenshot entries that are clearly marked as work in progress).

Clipboard history is entirely local: captured text, rich text / HTML, links and PNG images live in a local SQLite database. There is no account and no cloud clipboard history.

### Highlights

- **Capture & dedupe**: a background poller captures plain text, rich text / HTML, links and PNG images, merging repeated items and refreshing their timestamp.
- **Smart type detection**: colors, emails, phone numbers, Windows / Unix paths and JSON receive their own type name, icon and header palette — without misclassifying fragments inside normal prose.
- **Source app**: card headers append the detected source (for example “just now · Chrome”) and the detail window shows “from Chrome”. Detection is best-effort on both platforms and can be missing or inaccurate for background or delayed writers.
- **Search & categories**: type-to-search, up to 12 dot colors for custom categories, “Clipboard” as the uncategorized inbox, drag-to-file, a context-menu move flow and cascade deletion of a category’s items.
- **Keyboard first**: arrow keys move cards, `Enter` copies, `Ctrl+Enter` opens a separate detail window, `Ctrl+P` pins and `Ctrl+D` deletes. Typing in the search field takes precedence for editing keys.
- **Separate detail window**: scrollable, selectable full text with `Ctrl+C` support, plus images, type, relative time, source, character count or image dimensions.
- **Settings popover**: start monitoring, hide on focus loss, close after copying with Enter, clear history and manage categories.
- **Widget board**: five-day Open-Meteo forecast (Beijing, click to refresh, 30-minute in-memory cache), clipboard counts and monitoring status; the three unfinished tools are explicitly labelled as in development.
- **Desktop integration**: global `Alt+V`, system tray, dedicated top-level settings and detail windows, and 16 px rounded corners.
- **Persistence**: SQLite with in-place migration for older schemas (`pinned`, `source_app` and the category tables).

### Download

Get the latest files from [GitHub Releases](https://github.com/turntoarctic/waw/releases):

| Platform | Release file | Status |
| --- | --- | --- |
| Windows x64 | `gpui-hello-windows-x86_64.zip` (unzip, run `gpui-hello.exe`) | Verified primary platform (Windows 11 24H2) |
| macOS arm64 | `gpui-hello-macos-arm64.tar.gz` (extract, run `gpui-hello`) | Shared sources and native bridges implemented; not yet fully tested on a Mac |

- **Nightly**: every push to `master` refreshes a pre-release called [`nightly`](https://github.com/turntoarctic/waw/releases/tag/nightly).
- **Versioned release**: push a `v*` tag, for example:
  ```bash
  git tag v0.1.0
  git push origin v0.1.0
  ```
- Every release includes `SHA256SUMS.txt`. Builds are not code-signed yet, so Windows SmartScreen or macOS Gatekeeper may warn about an unknown developer.

### Keyboard shortcuts

| Action | Keys |
| --- | --- |
| Show / hide the clipboard panel | `Alt+V` |
| Move selection (search field unfocused) | `←` / `→`, `Home` / `End` for ends |
| Switch category | `Ctrl+←` / `Ctrl+→` |
| Jump to item 1–9 | `Ctrl+1..9` |
| Copy current item back to the clipboard | `Enter` or double-click |
| Open the detail window | `Ctrl+Enter` |
| Pin / unpin | `Ctrl+P` |
| Delete current item | `Ctrl+D` |
| Open search | Click the magnifier or just start typing; `Esc` clears, collapses, then closes |

### Run from source

You need a stable Rust toolchain and the platform C/C++ build environment (Windows: MSVC Build Tools; macOS: Xcode Command Line Tools).

```bash
git clone https://github.com/turntoarctic/waw.git
cd waw
cargo run
```

Checks and local packaging:

```bash
cargo fmt --check
cargo test
cargo clippy --all-targets
cargo build
```

```powershell
./scripts/package-windows.ps1
```

```bash
./scripts/package-macos.sh
```

The database defaults to `gpui-toolbox/toolbox.db` under the system application-data directory. Set `GPUI_TOOLBOX_DATA_DIR` to an isolated folder while developing. Debug-only switches in `src/app/dev.rs` are compiled out of release builds.

### Automated packages and releases

`.github/workflows/release.yml` packages automatically:

- **Push to `master`** — builds Windows and macOS assets and creates or updates the `nightly` pre-release;
- **Push a `v*` tag** — creates or updates a versioned release with generated release notes;
- **Manual run** — the Actions page’s `workflow_dispatch`.

Each platform job runs `cargo build --release --locked` on a native runner and then calls `scripts/package-windows.ps1` or `scripts/package-macos.sh`. The publish job collects the assets, creates `SHA256SUMS.txt`, and uploads everything with the GitHub CLI. The workflow declares `contents: write` so `GITHUB_TOKEN` can create the release and tag.

### Documentation site

The GitHub Pages source lives in [`docs/`](docs/index.html) and is deployed by `.github/workflows/pages.yml` on every push to `master`:

**<https://turntoarctic.github.io/waw/>**

The site includes a language switch, features and screenshots, shortcuts, downloads, platform status, and development/release notes. Deeper design documents (Chinese):

- [Clipboard panel redesign notes](docs/clipboard-paste-redesign.md)
- [Windows / macOS compatibility](docs/cross-platform.md)

> Before the first deployment, set `Settings → Pages → Build and deployment → Source` to **GitHub Actions**, then re-run `Deploy docs to GitHub Pages`. `GITHUB_TOKEN` cannot create a Pages site for the first time, so a repository administrator needs to enable it once in the web UI.

### Platform notes and known limits

- **Windows is the verified platform**: Windows 11 24H2, with `cargo test`, clippy, formatting and build passing.
- **macOS**: shared UI, SQLite, polling, and native clipboard write-back / source detection code are implemented. Full compilation and on-device validation could not be done on this Windows development machine; see the [platform matrix](docs/cross-platform.md). The macOS arm64 release asset is experimental and unsigned.
- **Background**: the stable look uses a light gray main panel with white settings, detail windows, context menus and card bodies, plus colorful card headers and dark text. System acrylic blur and background-only transparent windows did not work reliably on the test Windows machine and were rolled back; macOS vibrancy is untested.
- **Source detection is best-effort**, not a protocol guarantee. Some applications and background writers will be missing or misattributed.

### Project layout

```text
src/                      Rust application sources
  app/                    Assembly, tray, hotkey and event bridge
  paste/                  Clipboard panel: layout, state, actions, cards and popovers
  toolbox.rs              Desktop widget board
  clipboard.rs            Clipboard sampling and type detection
  store.rs                SQLite persistence and migrations
  platform.rs             Windows / macOS native bridges
  ui/theme.rs             Light gray background and white surface theme tokens
docs/                     GitHub Pages static site and screenshots
scripts/                  Release packaging scripts
.github/workflows/        Release and Pages workflows
```
