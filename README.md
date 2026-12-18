# 桌面工具箱（gpui-hello）

一个基于 Rust、`gpui-kit`（GPUI + gpui-component）的桌面工具箱，当前完整实现的是 **Paste 风格的剪贴板管理**；截图、OCR、密码管理仍是占位工具。

工具箱主窗口是暖色小组件看板：一个整合了状态、统计、监听开关和操作的剪贴板小组件，下面直接列出截图、OCR、密码管理；标题栏提供拖拽、最小化、最大化/还原和关闭按钮。

![工具箱小组件面板](docs/screenshots/toolbox-widgets.png)

参考 Paste 演示视频重做的底部悬浮面板：暖奶油色圆角窗口、彩色头部卡片与圆点分类标签。

![剪贴板面板](docs/screenshots/clipboard-overlay-main.png)

搜索框未展开时直接键入字符或点击搜索图标，会展开蓝色描边的搜索框，分类标签收起为彩色圆点：

![搜索展开状态](docs/screenshots/clipboard-overlay-search.png)

按 `Enter` 复制后会在卡片区底部显示绿色「复制成功」提示：

![回车复制成功提示](docs/screenshots/clipboard-overlay-copy-success.png)

## 已有能力

- 后台监听剪贴板，支持纯文本、富文本/HTML、链接、图片；SQLite 持久化、重复内容去重
- 应用图标来自根目录 `icon.png`：同一份图标用于 exe/资源管理器、任务栏与 Alt+Tab 窗口图标、系统托盘（Windows 资源 ID 1 由 `build.rs` 编入）
- 工具箱窗口：小组件看板布局（剪贴板 + 截图 / OCR / 密码管理直接列出，不额外分组）；最小化、最大化/还原和关闭按钮可用；关闭窗口只移除窗口，应用常驻托盘，托盘「打开工具箱」会恢复最小化窗口或重建已关闭的窗口
- `Alt+V` 在主显示器底部居中唤出暖色圆角悬浮窗口，底边距屏幕底部 10px；生产窗口使用顶层 PopUp（Windows 上 `WS_EX_TOPMOST`），层级最高，覆盖任务栏区域也不被遮挡；入场从底向上滑入、失焦自动隐藏
- 窗口宽度约为屏幕宽度的 98%，窗口高 300px；卡片为 244×200px，横向稍超出时会显示下一张的边缘，可用方向键自动滚动到选中项
- 所有卡片固定为 244×200px（不伸缩、不随类型或内容变高变宽）；超出卡片的正文、长链接、图片和底部信息会被裁切或省略；卡片按类型使用高饱和彩色头部（链接有绿/蓝/橙/黑变体，文本黄/橙、富文本橙/黄、图片红/粉），头部含类型、相对时间和图标，正文为文本、链接预览或图片缩略图，底部显示来源/字符数
- 未搜索时为「搜索图标 + 当前分类胶囊 + 彩色圆点分类标签」；分类是剪贴板（全部）/ 文本 / 链接 / 图片 / 收藏，和全文搜索可叠加
- 单条置顶（持久化）、单条删除、清空历史、收藏优先排序、按需加载更早历史（每页 100 条）
- 回车只复制当前项到剪贴板，面板保持打开并提示「复制成功」；双击卡片仍可粘贴并关闭

## 面板快捷键

| 操作 | 按键 |
| --- | --- |
| 逐条选择 | `←` / `→`（`Home` / `End` 首尾） |
| 切换分类 | `Ctrl+←` / `Ctrl+→` |
| 直选第 1–9 项 | `Ctrl+1..9` |
| 复制当前项并提示「复制成功」 | `Enter`（`Ctrl+Enter` 同效） |
| 粘贴当前项并关闭 | 双击卡片 |
| 置顶 / 取消置顶 | `Ctrl+P` |
| 删除当前项 | `Ctrl+D` |
| 搜索 | 点击搜索图标或直接键入字符展开；`Esc` 先清空搜索词，再收起搜索框，再关闭面板 |

> 搜索框聚焦时，裸 `Delete` 会被输入框的编辑键位先消费，所以删除使用带修饰键的 `Ctrl/Cmd+D`。

## 项目结构

```text
build.rs                 把 assets/icon.ico 编入 Windows exe 图标资源（来自 icon.png）
icon.png                 应用图标源文件
assets/icon.ico          由 icon.png 生成的多尺寸 ICO（16–256px）
src/
  main.rs                 入口，只保留模块声明
  app/
    mod.rs                应用装配、主窗口、热键、托盘、后台事件桥
    tray.rs               托盘菜单
    dev.rs                仅调试构建启用的自动化验收开关
  clipboard.rs            剪贴板稳定采样、类型归一、去重哈希
  store.rs                SQLite 持久化（含 v1 → v2 置顶字段迁移）
  platform.rs             焦点记录/恢复、多格式写剪贴板、CF_HTML 信封
  overlay.rs              置顶快捷窗口的创建与显隐生命周期
  toolbox.rs              工具箱小组件看板（剪贴板小组件 + 三个工具小组件）
  paste/
    mod.rs                面板根视图、搜索框订阅、窗口构造
    layout.rs             面板/卡片/分页尺寸常量
    model.rs              纯状态：类型识别、筛选、搜索、排序、选中、时间与元信息
    actions.rs            状态变更 + Store/系统剪贴板副作用 + 键盘路由
    view.rs               只做视图快照与布局编排
    thumbs.rs             图片缩略图懒加载缓存（失败也缓存）
    components/
      header.rs           分类胶囊/圆点、展开搜索框
      clip_card.rs        彩色头部横向卡片（文本/链接/图片预览）
      toast.rs            复制成功 / 写入失败的浮动提示条
      footer.rs           快捷键提示（右下角不再显示位置计数）
      empty_state.rs      空历史/无搜索结果/空分类
  ui/
    theme.rs              面板的暖奶油色浅色令牌、卡片头部色板与渐变辅助
    widgets.rs            共享小组件：图标、键帽、次按钮
```

设计说明见 [Paste 式剪贴板面板改版说明](docs/clipboard-paste-redesign.md)。

## 开发与验证

```powershell
cargo fmt
cargo test
cargo build
cargo run
```

数据库默认位于系统应用数据目录下的 `gpui-toolbox/toolbox.db`。旧版数据库启动时会原地补上 `pinned` 列，不丢失已有历史。

开发时可设置 `GPUI_TOOLBOX_DATA_DIR` 指向隔离目录，避免调试读写真实剪贴板历史。`app/dev.rs` 中的其余开关只在 debug 构建生效，用来做可复现的界面自动化验收，不影响正常启动。
