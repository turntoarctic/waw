# 工具箱框架 + 剪贴板 v1 实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 跨平台桌面工具箱框架 + 完整可用的剪贴板管理（Paste 式快捷条、SQLite 持久化、全局热键、托盘、焦点恢复粘贴）。

**Architecture:** 单 crate。arboard 轮询线程 → mpsc → gpui 主线程事件桥（100ms 轮询合并热键/托盘/剪贴板事件）→ Store(SQLite) 去重落盘 → 快捷条窗口（每次唤出重建，无 hide API）。快捷条是多工具宿主，v1 只渲染剪贴板模式。Windows/macOS 各有薄辅助层（焦点恢复、多格式写剪贴板）。

**Tech Stack:** gpui-kit 1.0（gpui 0.3 + gpui-component 1.0）、arboard、rusqlite(bundled)、global-hotkey、tray-icon、enigo、image、dirs、windows(mac 另注)。

**Spec:** `docs/superpowers/specs/2026-12-17-toolbox-clipboard-design.md`

## Global Constraints

- 开发验证平台 Windows 11；macOS 兼容为最佳努力（cfg 隔离，真机验证留待后续，代码加 `shortcut:` 注释）
- 平台辅助层只做"每平台几十行"的系统 API 薄封装，不手写大件
- 热键 Alt+V = 剪贴板快捷条；单条历史 >10MB（PNG 编码后）跳过；DB 永久保留；面板先显最近 100 条，左滚按需加载
- Paste UI 数值：条高 140px、卡片 150×110、圆角 10px、间距 10px、出现动效滑下+淡入 ~150ms、背景深色 85% 不透明
- 非目标（禁止顺手实现）：收藏/置顶、按类型筛选、云同步、Boards、开机自启、更多设置项、OCR/密码实装
- 提交信息结尾加 `Co-Authored-By: Claude Code <noreply@anthropic.com>`

## Review Focus

1. **剪贴板被占用**（别的程序正 OpenClipboard）：轮询必须跳过本轮、下轮再试，不 panic 不退出——Task 3 的 classify 错误路径 + 轮询线程 catch。
2. **坏 HTML**（未闭合标签/含 script/超长）：strip_html 不 panic、产出合理预览——Task 2 的 strip_html 测试。
3. **重复复制同一内容**：连按 10 次 Ctrl+C 只有一条历史且置顶——Task 2 的 upsert 去重测试。
4. **搜索后操作**：←/→、数字键、回车作用于过滤后列表而非全量（结果集为空时回车不误发）——Task 6 的 move_selection/filter 测试。
5. **超限图片**：>10MB 被跳过后，随后的小图片仍正常入库、列表不乱序——Task 3 的 cap 测试。

---

### Task 1: 依赖与可运行的骨架（工具箱窗口）

**Files:**
- Modify: `Cargo.toml`
- Modify: `src/main.rs`

**Interfaces:**
- Produces: `main.rs` 里 `gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(...)` 启动，`gpui_kit::init(cx)`，工具箱窗口用 `gpui_kit::open_window(opts, cx, |_, cx| cx.new(|_| Toolbox))`（返回 `Task<Result<WindowHandle<T>>>`，`.detach_and_log_err(cx)`）。后续任务都挂进这个 run 闭包。

- [ ] **Step 1: 加依赖**

```bash
cargo add arboard global-hotkey tray-icon enigo image dirs
cargo add rusqlite
cargo add tempfile --dev
```

然后在 Cargo.toml 给 rusqlite 手工加 `features = ["bundled"]`，给 windows（Task 4 再加）预留。

- [ ] **Step 2: 重写 `src/main.rs`**：Hello-world 换成 gpui 应用：`gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| { gpui_kit::init(cx); gpui_kit::open_window(WindowOptions{ window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(720.), px(480.)), cx))), titlebar: Some(TitlebarOptions{ title: Some("工具箱".into()), ..Default::default() }), ..Default::default() }, cx, |_, cx| cx.new(|_| Toolbox)).detach_and_log_err(cx); })`；`struct Toolbox` 先渲染一个 `TitleBar::new("工具箱")` + 居中 Label"工具箱骨架"。

- [ ] **Step 3: 编译并冒烟**

Run: `cargo build`
Expected: 零错误。`cargo run` 弹出 720×480 普通窗口（人工确认后关闭）。

- [ ] **Step 4: Commit**

```bash
git add -A && git commit -m "feat: gpui app skeleton with toolbox window

Co-Authored-By: Claude Code <noreply@anthropic.com>"
```

### Task 2: 数据模型与 SQLite 存储层

**Files:**
- Create: `src/store.rs`（含 `ClipItem`）
- Modify: `src/main.rs`（加 `mod store;`）
- Test: `src/store.rs` 底部 `#[cfg(test)]`

**Interfaces:**
- Consumes: Task 3 的 `NewClip`（本任务先在 store.rs 定义，Task 3 复用）
- Produces:
  - `pub struct NewClip { pub ts: i64, pub hash: u64, pub text: Option<String>, pub html: Option<String>, pub image_png: Option<Vec<u8>> }`
  - `pub struct ClipItem { pub id: i64, pub ts: i64, pub hash: u64, pub text: Option<String>, pub html: Option<String>, pub image_png: Option<Vec<u8>> }`
  - `pub struct Store`：`open(path: &Path) -> rusqlite::Result<Self>`（建表 + `PRAGMA user_version` 迁移位）；`upsert(&self, n: &NewClip) -> rusqlite::Result<Option<ClipItem>>`（按 `n.hash` 去重：已有则只更新 ts 并返回该条=需要置顶；与最新一条同 hash 则返回 None=无操作；否则插入返回 Some）；`recent(&self, limit: i64) -> rusqlite::Result<Vec<ClipItem>>`（ts 降序）；`older_than(&self, ts: i64, limit: i64) -> rusqlite::Result<Vec<ClipItem>>`；`clear(&self) -> rusqlite::Result<usize>`
  - 表：`items(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER NOT NULL, hash INTEGER NOT NULL, text TEXT, html TEXT, image BLOB)`

- [ ] **Step 1: 写失败测试**（`store.rs` 内，`tempfile::tempdir()` 供 db 路径）：① `upsert` 新插入返回 Some 且 `recent` 按新→旧；② 同 hash 二次 upsert：id 不变、ts 更新、`recent` 长度仍 1；③ 与当前最新同 hash → 返回 None；④ `older_than` 分页：recent(2) 后 older_than(最后一条 ts, 10) 拿到余下；⑤ `clear` 后 recent 为空。

- [ ] **Step 2: 跑测试确认失败**

Run: `cargo test store`
Expected: 编译错误（Store 不存在）。

- [ ] **Step 3: 实现 store.rs**（rusqlite 常规用法；`upsert` 逻辑：先 `SELECT id,ts,hash FROM items WHERE hash=?1 ORDER BY ts DESC LIMIT 1` 分支处理）

- [ ] **Step 4: 跑测试确认通过**

Run: `cargo test store`
Expected: PASS。

- [ ] **Step 5: Commit**

```bash
git add -A && git commit -m "feat: clip data model + sqlite store with dedupe

Co-Authored-By: Claude Code <noreply@anthropic.com>"
```

### Task 3: 剪贴板类型归一与轮询线程

**Files:**
- Create: `src/clipboard.rs`
- Modify: `src/main.rs`（`mod clipboard;`）

**Interfaces:**
- Consumes: `store::NewClip`
- Produces:
  - `pub struct Sampled { pub text: Option<String>, pub html: Option<String>, pub image: Option<(u32, u32, Vec<u8>)> }`（RGBA）
  - `pub fn strip_html(s: &str) -> String`（去标签、解 `&amp;&lt;&gt;&quot;&#39;`、压空白）
  - `pub fn preview_text(item: &ClipItem) -> String`（主格式预览：html→strip_html、text→原文、image→"[图片]"）
  - `pub fn content_hash(s: &Sampled) -> u64`（主格式：html 优先→text→image 像素字节；DefaultHasher）
  - `pub fn classify(last_hash: Option<u64>, s: &Sampled) -> Option<NewClip>`（`content_hash(s)==last_hash`→None；不同→NewClip{hash, ...}；PNG 编码后 >`MAX_ITEM_BYTES: usize = 10*1024*1024` → image 置 None 再判：整体为空→None，否则保留文本部分）
  - `pub fn spawn_poller(pause: std::sync::Arc<std::sync::atomic::AtomicBool>) -> std::sync::mpsc::Receiver<NewClip>`（独立线程，本地保存 `last_hash: Option<u64>`，每轮 classify 后更新；300ms sleep；每轮：先 `get().text`，成功→Sampled{text,html:`get().html`.ok()}；text 为 NoContent→试 `get().image`→Sampled{image}；任何 Err（含剪贴板被占用）→跳过本轮，不 panic）

- [ ] **Step 1: 写失败测试**（clipboard.rs 内）：① strip_html 对 `"<p>a&amp;b</p><script>x</script>未闭合<div>c"` 不 panic 且产出含 `a&b`、不含 `x`/标签；② content_hash 对同 Sampled 稳定、对 html/text/image 三种主格式互不相同；③ classify：同 hash→None、新 hash→Some、text+html 同时存在时 NewClip 同时带两个字段；④ image PNG 超 10MB（构造大 Vec）→ NewClip.image_png 为 None；⑤ 主格式为 html 时 preview_text 不含标签。
- [ ] **Step 2:** `cargo test clipboard` → 编译失败。
- [ ] **Step 3: 实现**（纯函数 + spawn_poller：`Clipboard::new()` 失败则线程 sleep 1s 重试；循环里所有 `get()` 包 `match Err(_) => continue`）
- [ ] **Step 4:** `cargo test` 全绿。
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: clipboard capture pipeline (poll thread + classify)

Co-Authored-By: Claude Code <noreply@anthropic.com>"`

### Task 4: 平台辅助层（焦点恢复 + 多格式写剪贴板）

**Files:**
- Create: `src/platform.rs`
- Modify: `src/main.rs`（`mod platform;`）

**Interfaces:**
- Produces（跨平台统一签名，cfg 内部分实现）:
  - `pub struct SavedFocus(_)`（win: `windows` crate `HWND`；mac: app 路径+pid）
  - `pub fn capture_focus() -> Option<SavedFocus>`
  - `pub fn restore_focus(f: SavedFocus) -> bool`
  - `pub fn write_clipboard_multi(text: Option<&str>, html: Option<&str>) -> anyhow::Result<()>`
- Windows 实现要点：`GetForegroundWindow` / `SetForegroundWindow`；写剪贴板：`OpenClipboard(ptr::null_mut())`（忙则 sleep 10ms 重试 5 次）→`EmptyClipboard`→text 走 `CF_UNICODETEXT`（UTF-16LE+null，`GlobalAlloc(GMEM_MOVEABLE)`）→html 走 `RegisterClipboardFormatW("HTML Format")`；`CloseClipboard` 兜底。html 用 CF_HTML 信封（偏移定义唯一确定，测试钉住）：

```rust
/// CF_HTML 信封。头 4 行各是 10 位十进制偏移 + \r\n：
/// StartHTML=<html> 在全文的字节偏移，EndHTML=全文总长，
/// StartFragment=头长+pre.len()，EndFragment=StartFragment+frag.len()
/// 因偏移位数不定，标准做法：先以 0 占位生成头 -> 量出头长 -> 二次格式化
pub fn build_cf_html(html: &str) -> String {
    let pre = "<html><body><!--StartFragment-->";
    let post = "<!--EndFragment--></body></html>";
    // 两轮 format!（占位 -> 实算偏移）
    todo!()
}
```

macOS：objc2/objc2-app-kit 做 `NSWorkspace.frontmostApplication` 记录 + `activate` 恢复、`NSPasteboard` declareTypes 多格式写入；Windows 上无法编译验证，实现后加注释 `shortcut: mac 路径未经真机验证, 有 mac 机器时手动验证`。

- [ ] **Step 1: 写失败测试**：`build_cf_html("<b>hi</b>")` 断言：以 `"Version:0.9\r\n"` 开头；四个偏移都是 10 位数字；按偏移切片取出 `StartFragment..EndFragment` 恰为 `<b>hi</b>`；全长==EndHTML。
- [ ] **Step 2:** `cargo test platform` → 编译失败。
- [ ] **Step 3: 实现**（windows 部分：Cargo.toml `cargo add windows --features Win32_Foundation,Win32_UI_WindowsAndMessaging,Win32_System_DataExchange,Win32_System_Memory,Win32_System_Ole`；capture_focus 在热键回调线程调用即可）
- [ ] **Step 4:** `cargo test platform` PASS + `cargo build` 通过（mac 分支不参与 win 构建）。
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: platform helpers (focus restore, multi-format clipboard write)

Co-Authored-By: Claude Code <noreply@anthropic.com>"`

### Task 5: 快捷条宿主窗口（多工具框架）

**Files:**
- Create: `src/overlay.rs`
- Modify: `src/main.rs`（`mod overlay;`）

**Interfaces:**
- Consumes: `store::ClipItem`
- Produces:
  - `pub enum OverlayMode { Clipboard }`（后续工具在此加变体）
  - `pub fn overlay_rect(display: Bounds<Pixels>, height: f32) -> Bounds<Pixels>`（全宽、顶对齐、高=height）
  - `pub struct Overlay { pub mode: OverlayMode, pub window: Option<WindowHandle<OverlayRoot>>, pub items: Vec<ClipItem>, pub selected: usize, pub query: String, pub thumbs: std::collections::HashMap<u64, Arc<RenderImage>>, pub saved_focus: Option<platform::SavedFocus> }`——整体由 `Arc<Mutex<Overlay>>` 共享：事件桥（Task 8）与窗口实体各持一份克隆
  - `pub struct OverlayRoot { pub overlay: Arc<Mutex<Overlay>>, pub store: Arc<Mutex<Store>> }`（gpui 实体；Render 里 lock 后分发）
  - `impl Overlay`：`toggle(&mut self, cx: &mut App)`（None→open；Some→close）、`close`（`window.update(.., window.remove_window())`，失败静默）、`open`（`gpui_kit::open_window`：`kind: WindowKind::PopUp`（若 Windows 上验证非置顶则换 `Floating`）、`window_background: WindowBackgroundAppearance::Transparent`、`focus: true`、`show: true`、`window_bounds: Windowed(overlay_rect(...))`；root=OverlayRoot）、`sync_from_store(&mut self, store: &Store)`（open 时调：items=store.recent(100), selected=0, query 清空）
  - `pub struct OverlayRoot`：Render 按 mode 分发（v1 → `paste_bar::render`，Task 6）；失焦关闭：渲染循环外用 100ms 桥（Task 8）查 `is_window_active`，false→close

- [ ] **Step 1: 写失败测试**：`overlay_rect(Bounds{x,y:0,size:1440×900}, 140.0)` == Bounds{x:0,y:0,size:1440×140}（顶对齐全宽）。
- [ ] **Step 2:** `cargo test overlay` → 编译失败。
- [ ] **Step 3: 实现**（几何纯函数 + open/close/toggle；OverlayRoot 先渲染占位 div 全条背景，Task 6 接内容）
- [ ] **Step 4:** `cargo test` 全绿；`cargo build` 通过。
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: overlay host window (multi-tool shell, close/reopen lifecycle)

Co-Authored-By: Claude Code <noreply@anthropic.com>"`

### Task 6: 剪贴板 Paste 条视图 + 回车粘贴

**Files:**
- Create: `src/paste_bar.rs`
- Modify: `src/overlay.rs`（OverlayRoot 接入 PasteBar）、`src/main.rs`（`mod paste_bar;`）

**Interfaces:**
- Consumes: `ClipItem`、`preview_text`、`Overlay{items,selected,query,thumbs}`、`platform::{capture_focus, restore_focus, write_clipboard_multi}`、`store::Store`
- Produces:
  - `pub fn move_selection(cur: usize, delta: isize, len: usize) -> usize`（clamp 不回绕；len=0→0）
  - `pub fn filtered<'a>(items: &'a [ClipItem], q: &str) -> Vec<usize>`（返回命中下标；匹配 preview_text 大小写不敏感 contains；空 query=全量）
  - `pub fn render(root: &mut OverlayRoot, window: &mut Window, cx: &mut Context<OverlayRoot>) -> impl IntoElement`（Task 5 的 OverlayRoot.Render 调用）：lock `root.overlay` 后渲染——条背景（半透明深色 85%）、横向滚动卡片行、右端搜索框（gpui-component 输入框，输入即改 query 并重置 selected）、卡片视觉按 Global Constraints 数值、URL 内容（preview 以 http:// 或 https:// 开头）渲染链接样式、选中卡主题色描边（`ActiveTheme`）、数字键 1..9 直选过滤后第 n 个、Enter/Esc/←/→ 键位；出现动效：gpui animation（行滑下+淡入 ~150ms）
  - 左滚分页：横向滚动条滚到最左端时，经 `root.store` 调 `older_than(items 最后一条 ts, 100)` 追加进 overlay.items（一次，直到再次滚动触发）
  - Enter 流程：取过滤后列表 `selected` 对应 item → `write_clipboard_multi(item.text.as_deref(), item.html.as_deref())`（image-only item：arboard `set(ClipboardContent::Image)`）→ overlay close → `restore_focus(overlay.saved_focus.take())` → 100ms 后 enigo `Key::Control Press / 'v' Click / Control Release`（cx.spawn + `Timer::after`；Enigo 存 `Arc<Mutex<Enigo>>`，放 OverlayRoot 字段）
- [ ] **Step 1: 写失败测试**：move_selection(0,-1,5)==0、(4,1,5)==4、(2,3,5)==4、(x,_,0)==0；filtered 空查询返回全下标、过滤命中正确、`selected` 越界时 render 不 panic（单测 filtered 长度与 selected clamp 即可）。
- [ ] **Step 2:** `cargo test paste_bar` → 编译失败。
- [ ] **Step 3: 实现**（图片缩略图：`thumbs` 未命中时 `image::load_from_memory(png)`→`resize(300,300,FilterType::CatmullRom)`→`RenderImage::new(vec![Frame::new(rgba)])` 存缓存；`img().source(ImageSource::Render(arc))` 渲染）
- [ ] **Step 4:** `cargo test` 全绿 + `cargo build`。
- [ ] **Step 5: Commit** `git add -A && git commit -m "feat: paste bar UI + enter-to-paste with focus restore

Co-Authored-By: Claude Code <noreply@anthropic.com>"`

### Task 7: 工具箱主窗口（工具列表 + 剪贴板设置）

**Files:**
- Modify: `src/main.rs`（Toolbox 实体：字段 `store: Arc<Mutex<Store>>`, `pause: Arc<AtomicBool>`, `overlay: Arc<Mutex<Overlay>>`；或 Create `src/toolbox.rs` 并 `mod toolbox;`——跟 main.rs 现状走，哪个改动小用哪个）

**Interfaces:**
- Consumes: `Store::clear`、`pause` 原子开关（Task 8 的桥与轮询线程共用）、`overlay.toggle`（"打开面板"按钮）
- Produces: 工具箱窗口渲染：TitleBar"工具箱" + 工具卡列表（剪贴板=启用卡：状态文字 + "打开面板"按钮→`overlay.toggle`；截图/OCR/密码管理=灰色"开发中"）+ 剪贴板设置区（`Switch` 监听开关→`pause` 存取；"清空历史"按钮→`store.clear()` + `overlay.lock().items` 清空）
- 失焦/关闭策略：`on_window_should_close` 返回 false + `window.minimize_window()`（应用不退出）；托盘"打开工具箱"→ `activate_window()`

- [ ] **Step 1: 实现**（UI 无自动化测试；逻辑都是既有方法调用）
- [ ] **Step 2:** `cargo build` + 冒烟：点开关（轮询停/续由 Task 8 验证）、点清空（历史清空）
- [ ] **Step 3: Commit** `git add -A && git commit -m "feat: toolbox window (tool cards, clipboard settings)

Co-Authored-By: Claude Code <noreply@anthropic.com>"`

### Task 8: 装配——托盘、热键、事件桥、端到端验收

**Files:**
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: 前 7 个任务全部产物
- Produces: 完整应用。启动顺序：store::open(dirs::data_dir().join("gpui-toolbox")/"toolbox.db") → toolbox 窗口 → spawn_poller → tray → hotkey → `cx.spawn` 100ms 桥循环（GlobalHotKeyEvent::receiver() + MenuEvent::receiver() + mpsc rx + 快捷条失焦检查），循环内所有 UI 更新走 App handle `update`。热键注册：`GlobalHotKeyManager::new()`、`HotKey::new(Some(Modifiers::ALT), Code::KeyV)`，`event.state()==HotKeyState::Pressed` 且 overlay 关闭时：`overlay.saved_focus = capture_focus()` 再 `overlay.toggle`（open 路径里 `sync_from_store`）。托盘：`TrayIconBuilder::new().icon(...默认图标可先用托盘库自带/内置 svg).menu(打开工具箱/退出)`。退出菜单项→`cx.quit()`。

- [ ] **Step 1: 实现装配**
- [ ] **Step 2:** `cargo test` 全绿 + `cargo build` 零警告级错误
- [ ] **Step 3: 端到端人工验收清单**（`cargo run` 逐条验证）：复制文本→Alt+V 弹条、卡片新→旧；复制浏览器富文本→一条记录、贴回记事本有纯文本、贴回浏览器有格式；Win+Shift+S 截图→图片卡片缩略图；←/→/数字键/搜索过滤；Enter 贴回原窗口（焦点恢复）；Esc/点条外关闭；重复复制同内容不新增；关工具箱窗口应用不退、托盘"打开工具箱"唤回；暂停开关停轮询（复制不进历史，热键仍能看旧历史）；清空历史生效；重启应用历史还在；托盘退出干净。
- [ ] **Step 4: Commit** `git add -A && git commit -m "feat: tray, hotkey, event bridge; e2e verification

Co-Authored-By: Claude Code <noreply@anthropic.com>"`
