# 桌面工具箱（gpui-hello）

一个基于 Rust、`gpui-kit`（GPUI + gpui-component）的桌面工具箱，当前完整实现的是 **Paste 风格的剪贴板管理**；截图、OCR、密码管理仍是占位工具。

![剪贴板面板](docs/screenshots/clipboard-overlay-main.png)

按 `Enter` 复制后会在卡片区底部显示绿色「复制成功」提示：

![回车复制成功提示](docs/screenshots/clipboard-overlay-copy-success.png)

## 已有能力

- 后台监听剪贴板，支持纯文本、富文本/HTML、链接、图片；SQLite 持久化、重复内容去重
- `Alt+V` 在屏幕顶部唤出剪贴板面板：横向卡片、方向键选择、入场动效、失焦自动隐藏
- 窗口宽度铺满屏幕宽度并贴顶，无外边距、无外阴影，内部间距紧凑
- 类型筛选（全部 / 文本 / 链接 / 图片 / 收藏）与全文搜索，可叠加使用
- 单条置顶（持久化）、单条删除、清空历史、收藏优先排序、按需加载更早历史（每页 100 条）
- 回车只复制当前项到剪贴板，面板保持打开并提示「复制成功」；双击卡片仍可粘贴并关闭

## 面板快捷键

| 操作 | 按键 |
| --- | --- |
| 左右选择 | `←` / `→`（`Home` / `End` 首尾） |
| 切换分类 | `Ctrl+←` / `Ctrl+→` |
| 直选第 1–9 项 | `Ctrl+1..9` |
| 复制当前项并提示「复制成功」 | `Enter`（`Ctrl+Enter` 同效） |
| 粘贴当前项并关闭 | 双击卡片 |
| 置顶 / 取消置顶 | `Ctrl+P` |
| 删除当前项 | `Ctrl+D` |
| 搜索 | 直接输入；`Esc` 先清空搜索，再按一次关闭 |

> 搜索框聚焦时，裸 `Delete` 会被输入框的编辑键位先消费，所以删除使用带修饰键的 `Ctrl/Cmd+D`。

## 项目结构

```text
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
  toolbox.rs              工具箱主窗口视图
  paste/
    mod.rs                面板根视图、搜索框订阅、窗口构造
    layout.rs             面板/卡片/分页尺寸常量
    model.rs              纯状态：类型识别、筛选、搜索、排序、选中、时间与元信息
    actions.rs            状态变更 + Store/系统剪贴板副作用 + 键盘路由
    view.rs               只做视图快照与布局编排
    thumbs.rs             图片缩略图懒加载缓存（失败也缓存）
    components/
      header.rs           品牌、筛选标签、搜索框
      clip_card.rs        横向卡片
      toast.rs            复制成功 / 写入失败的浮动提示条
      footer.rs           快捷键提示、当前位置
      empty_state.rs      空历史/无搜索结果/空分类
  ui/
    theme.rs              面板的深色配色令牌与渐变辅助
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
