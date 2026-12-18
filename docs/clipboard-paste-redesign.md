# Paste 式剪贴板面板改版说明

日期：2026-12-17 · 状态：已实现（参考 `D:\workspace\al\card-1.mp4`、`card-2.mp4` 重做）

## 这次改版解决什么

原面板是贴顶、全屏宽、近黑色的横条：快捷实用，但和 Paste 演示视频里的产品气质差距很大，信息都压在一排小字上。这一版先重做悬浮的剪贴板窗口，随后又把工具箱主窗口改成了暖色小组件看板（见下文单独小节），按两个视频重新构建视觉和交互：

- `card-1.mp4`：屏幕底部悬浮的暖奶油色圆角面板，横向排开的彩色卡片，顶部是搜索图标 + 胶囊形当前分类 + 彩色圆点分类标签；
- `card-2.mp4`：点击搜索后，搜索框在原位展开成蓝色描边的大输入框，分类标签收起为彩色圆点；输入会即时过滤卡片。

数据层、快捷键和 SQLite 结构沿用之前实现，没有丢失历史/置顶/收藏等能力。

## 视觉方向

- **窗口与定位**：主显示器底部居中，底边距离屏幕底部 `10px`（仍覆盖任务栏区域）；生产窗口使用 `WindowKind::PopUp`（Windows 上加 `WS_EX_TOPMOST`），因此层级最高、不会被其他普通窗口或任务栏盖住。窗口几何与面板等大，没有外层透明 padding、外层阴影或贴边全宽形态。
- **整体**：深色半透明玻璃背景：主面板 `PANEL = 0x15161AB8`（约 72% alpha 的炭黑），16px 圆角、细浅色内描边 `PANEL_BORDER`；文字为近白 `TEXT_PRIMARY` 到 `TEXT_FAINT` 的中性灰阶，边框/悬停为低 alpha 白色，GPUI 全局主题为 `ThemeMode::Dark`。四个顶层窗口的 `WindowOptions.window_background` 使用 `WindowBackgroundAppearance::Blurred`；Windows 上 `acrylic.rs` 再为窗口设置 `WS_EX_LAYERED` 和 `SetLayeredWindowAttributes(alpha=190)`，整窗（含文字）统一以约 75% 不透明度合成到桌面之上，因此后面的窗口会透出来。本次 Windows 11 24H2 验收机上 DWM 模糊与旧 accent policy 都没有可见合成，所以观感是**无模糊的深色半透明**，不再把 DWM backdrop 作为依赖。设置/详情使用约 80% alpha 的 `WINDOW_SURFACE = 0x181920CC`，工具箱外壳用同样的 `0x15161AB8` 炭黑，搜索框 `0xFFFFFF14`、普通按钮 `0xFFFFFF1F`、选中胶囊 `0xFFFFFF29`；卡片正文是深色 `CARD_BODY = 0x1B1C20E6`，彩色头部/图标/强调蓝保留。
- **顶部 42px 导航条**：初始状态居中排列「搜索图标 → 分类标签条 → 最右侧加号」，右上角另有 `…`（打开独立透明 popover 窗口，见下表）。栏内顶部保留 `6px` 上边距，避免搜索按钮贴住窗口顶边；右上角 `…` 也下移到 `top: 12px`。**默认没有文本/链接/图片/收藏这些内置分类，只保留一个「剪贴板」分类**；自定义分类按创建顺序接在它后面。当前分类是蓝底白字胶囊（`ACCENT`），当前分类高度 28px、左右内边距 10px，其他标签内边距 6px、间距 6px。分类过多时**只有中间的自定义分类条横向滚动**——搜索按钮与「剪贴板」标签固定在最左侧，`+` 和 `…` 固定在右侧；选中或新增分类会自动把对应自定义分类滚入可视区（行内滚轮也可横向滚动）。
- **内容区**：`200×180` 彩色卡片（18px 圆角），横向间距收紧到 `10px`，卡片区域四周留白为左右 padding `20px`、上 `18px`、下 `42px`（底部同时给 toast 留空间，toast 不再压住卡片）。顶部栏为 42px（36px 内容区 + 6px 上边距），卡片顶部相对窗口顶为 y=60；窗口高相应变为 **282px**（`42 + 18 + 180 + 42`）。在 1920 屏幕、1536 逻辑宽度下宽约 `1504px`，可用内容宽 `1504 - 40 = 1464px`，`7×200 + 6×10 = 1460px`，7 张完整卡片仍能全部显示（右侧余 4px）；更窄屏幕会露出下一张的边缘，超出宽度时卡片轨道仍可横向滚动，方向键自动把选中项滚入可视区。
- **卡片结构**（`paste/components/clip_card.rs`）：
  - 44px 高饱和渐变头部（左上/右上圆弧与卡片 18px 圆角一致，右上图标块也圆角裁切）：类型名、相对时间；右上角是半透明图标块，用不同的图标区分文本/富文本/链接/图片/颜色/邮箱/电话/路径/JSON；
  - 内容主体：文本/富文本是深色正文；图片是缩略图，底部叠 `宽×高` 半透明胶囊；链接没有抓取网页截图，改为同色系的“网站预览”占位（域名、路径与骨架线），底部显示域名与 URL；
  - 底部：链接展示域名 + URL，文本/富文本居中展示字符数，图片没有 footer；
  - 类型配色：链接在绿/蓝/橙/黑之间变化，文本黄/橙，富文本橙/黄，图片红/粉；新增自动子类型使用专属配色：颜色紫、邮箱天蓝、电话绿、路径灰蓝、JSON 粉（`ui/theme.rs::kind_palette`）；置顶在类型名旁显示白色星标；
  - **所有卡片外层都固定为 `200×180`，`flex_grow_0()` + `flex_shrink_0()`，不随类型、内容、选中或 hover 改变宽高**；选中态改为 3px 蓝色描边 + 蓝色柔光阴影，未选中卡片有更淡边框与 hover 反馈，选中对比更强。
  - 卡片外层 `overflow_hidden`：文本/富文本正文超出固定高度就裁切在卡片内；链接域名、路径和底部信息单行 `truncate()`；图片 `ObjectFit::Cover` 裁切填满图片区。超长文本（验收中为 648 字）只会在卡片内部被裁切，不会把卡片撑高或撑宽。
  - 图片卡片的 image body 与 `img` 元素自身都设置 `rounded_bl/rounded_br(CARD_RADIUS - 2)`；之前只圆了外层卡片，图片按矩形绘制会盖住左下/右下两角，现在四角都与 18px 外轮廓一致。
- **搜索展开态**：搜索框获得焦点或已有查询词时，顶部变为居中的 `292×32` 圆角搜索框（比原来的 438px 缩短三分之一；蓝色 2px 描边 + 柔和蓝色阴影），里面有放大镜、`搜索剪贴板…` 占位（或有内容时的查询）、清空 X、过滤图标；右侧的「剪贴板」时钟圆点固定在搜索框旁，自定义分类圆点（均 24px，当前项蓝底白标）单独放在可横向滚动的标签条里，最右侧加号固定。
- **底栏**：底部快捷键提示条和键帽说明已经注释掉（`footer.rs` 不再挂载）；内容区顶部只留 8px、底部留 30px，卡片不再垂直居中而贴近分类栏。下方只保留复制成功/失败的浮动 toast。
- **复制反馈**：底部居中的浮动提示条（成功绿色「复制成功」/失败红色原因），约 1.6 秒后自动消失，切换条目或筛选时立刻清除。
- 所有按钮、空状态在 `ui/widgets.rs` 与 `paste/components/` 内独立渲染；没有为截图写死任何文案或固定数据。

## 交互设计

| 场景 | 交互 |
| --- | --- |
| 唤出 | 全局 `Alt+V`，或单击工具箱的剪贴板卡片。每次打开重新读取最近 100 条，重置为剪贴板（未分类收件箱）+ 无搜索词 + 选中第一项；根视图获得焦点。 |
| 浏览 | 搜索框未聚焦时：`←`/`→` 不循环地移动；`Home`/`End` 首尾；`Ctrl+1..9` 直跳。选中项自动滚入可视区。搜索框聚焦时这些键只编辑查询文本。 |
| 鼠标选卡片 | 单击只选中该项；双击执行与 `Enter` 相同的复制动作：写回剪贴板、默认保持打开并显示「复制成功」；开启「回车复制后关闭窗口」时成功后关闭窗口。不再自动发送 Ctrl+V。 |
| 来源应用 | 轮询判定新内容稳定后调用 `platform::clipboard_source_app()`。Windows：先用 `GetClipboardOwner` 取剪贴板写入窗口，空则退回 `GetForegroundWindow`；取窗口 PID（本进程直接返回 None，避免把自己写回的内容当成来源），`OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION)` + `QueryFullProcessImageNameW` 取可执行文件 stem，并对 Chrome / Microsoft Edge / VS Code / 微信 / 记事本等常见名称做友好映射。macOS：没有剪贴板所有者 API，使用 `NSWorkspace.sharedWorkspace().frontmostApplication()` 的 `NSRunningApplication.localizedName`（无本地化名时退回 bundleIdentifier），与本进程的 `currentApplication` 相同则返回 None。卡片头部第二行显示「刚刚 · Chrome」；详情元信息追加「来自 Chrome」。旧库记录 source_app 为 NULL、取不到时只显示时间。该识别是捕获时启发式：后台/延迟写入、快速切换前台窗口、提权进程或进程访问失败可能识别不到或识别为实际写入者；macOS 只能取前台应用，归因比 Windows 的剪贴板所有者更弱。详见 `docs/cross-platform.md`。 |
| 自动子类型 | `ClipKind` 除文本/富文本/链接/图片外，新增颜色、邮箱、电话、路径、JSON；`kind_of()` 对去除首尾空白后的整段文本做完整匹配（不会把普通句子里的片段当成子类型）。颜色接受 `#RGB/#RGBA/#RRGGBB/#RRGGBBAA` 与 `rgb()/rgba()/hsl()/hsla()`；邮箱要求 local@domain.tld；电话要求 7–15 位数字且只含 `+ - ( ) .` 和空格；路径要求 `C:\` 盘符、`\\server\...`、Unix `/...` 或 `~/...`；JSON 要求整体可被 `serde_json` 解析且为对象或数组。命中后卡片类型标签、专属图标和头部配色随之改变，详情元信息也显示同一类型；搜索继续按类型名匹配（搜「颜色」「邮箱」「电话」「路径」「JSON」即可过滤）。 |
| 初始搜索 | 搜索未聚焦时显示搜索图标和完整分类标签。点击放大镜会聚焦输入框并展开搜索；直接键入任意可见字符会把该字符作为查询词并立即展开。 |
| 搜索中 | 输入即时过滤（不区分大小写，预览文本和类型名都可命中），分类按钮保留为圆点/图标可点；`X` 清空查询词；蓝色描边搜索框与聚焦输入框保持同步。 |
| Esc 退出顺序 | 有查询词时先清空查询词（仍保持搜索态）→ 搜索框无查询词且聚焦时收起搜索框、焦点回到面板根节点 → 搜索未展开时关闭面板。 |
| 分类 | 顶部标签/圆点均可点击；`Ctrl+→` 下一个、`Ctrl+←` 上一个（循环，包含自定义分类），和搜索词是 AND 关系。搜索框聚焦时这两个组合键仍切换分类且只切换一次；分类改名输入框内则保留 Input 默认的按词移动光标。展开搜索时由紧凑圆点承担同样的分类切换。 |
| 新增分类 | 分类行最右侧的加号：新建一个**空分类**（不把当前可见条目放进新分类），自动选中新分类，并在分类行把标签切换成输入框并全选默认名「新分类」；输入框右侧是颜色下拉按钮（当前圆点 + 向下箭头），点击后在锚定的浮层 popover 中以六列两行显示 12 种颜色，选中色带勾并立即写库，名称输入框会重新获得焦点。按回车或失去焦点保存名称（空名回退「新分类」，重名自动追加序号）；分类名与颜色写入 SQLite 的 `categories` 表，重新打开面板仍保留。空分类显示「这个分类还是空的」占位提示。 |
| 拖动卡片到分类 | 卡片通过 GPUI `on_drag` 携带 `CardDrag { item_id, model }`，拖动预览用同一个 `card_visual` 渲染完整 200×180 卡片（头部、正文/缩略图、底部信息和当前选中描边），不是文字小标签；预览用拖动起点的 `cursor_offset` 放在指针下方 12px，不会遮住顶部分类标签，让投放目标的高亮可见。所有 idle 分类标签和搜索态分类圆点都是 drop target，并带 `.drag_over::<CardDrag>` 悬停反馈：非当前标签变为浅蓝底 + 2px 蓝色描边，当前标签保持蓝底并加白边，两者都有蓝色光晕。把卡片拖到分类名称上松手即可移入。一个条目最多属于一个自定义分类：目标为自定义分类时先清掉旧归属再写入目标（`Store::move_item_to_category` 单事务完成），拖到「剪贴板」则清掉所有自定义分类归属。「剪贴板」是未分类收件箱，`PasteState::visible()` 在没有选中自定义分类时会排除所有 `category_items` 中的条目，所以拖到自定义分类后卡片会立刻从当前「剪贴板」列表消失。移动后当前列表若不再包含该条目会重新钳制选中位置并显示成功 toast。 |
| 右键菜单 | 卡片 `on_aux_click` 打开定位在鼠标处的右键菜单：主菜单显示条目预览、「查看详情」「移动」以及红色警示的「删除」；点击删除后先关闭菜单，再删除当前条目（写库、当前列表和分类成员同步更新）。点「移动」切换到分类选择列表（剪贴板 + 所有自定义分类，当前归属高亮），点击即执行同样的移动逻辑。点击菜单外部或按 Esc 关闭。分类很多时，移动列表按窗口高度限制最大高度：条目预览、`移动到分类 · N 个`、`滚动查看更多` 提示和 `剪贴板` 选项固定在顶部，只有自定义分类区域通过 `overflow_y_scroll + ScrollHandle` 滚动，菜单不超出窗口底边；每次打开或点「移动」都会重置滚动位置。 |
| 查看详情 | 右键菜单「查看详情」或 `Ctrl+Enter` 会**新开一个独立的顶层详情窗口**（居中 760×560 逻辑像素，透明背景、16px 原生圆角、无系统标题栏，`WindowKind::PopUp`；视觉验收时可用 debug 环境变量改为 Normal）。窗口 `is_movable: true`，顶部标题区域设为 `WindowControlArea::Drag`，按住可以拖动窗口。不再在剪贴板窗口内绘制遮罩/弹窗：文本/链接/富文本显示完整预览文本（可滚动）及类型、相对时间、字符数、置顶状态；图片显示缩略图及原始宽高。正文使用 `gpui_kit::base::SelectableText`，与 `gpui_kit::open_window` 自动包裹的 `Root`/`TextSelectionLayer` 配合：可拖选或双击选词，按 `Ctrl+C` 将选中文字写入剪贴板。右上角 X、Esc 或窗口失去焦点时关闭并重新激活剪贴板窗口；详情窗口打开期间暂停剪贴板的失焦自动关闭。 |
| 分类管理与设置 popover | 剪贴板窗口右上角的 `…` 打开**独立的透明顶层 popover 窗口**（360×480 逻辑像素，无系统标题栏，锚定在按钮右侧附近）；位于屏幕底部时下方空间不足会翻到按钮上方，因而不受剪贴板窗口边界裁切。点击 X 或 Esc 关闭；popover 打开期间暂停剪贴板的失焦关闭，关闭后重新激活剪贴板窗口。内容包含「启动监听」（与工具箱卡片共享暂停标志，切换后两处同步）、「失焦自动隐藏」（控制事件循环的 auto-close）、「回车复制后关闭窗口」（成功后关闭剪贴板窗口；设置持久化到 SQLite `settings` 表的 `enter_closes_window`）以及「分类管理」列表：可逐条编辑名称（编辑行使用颜色下拉按钮，点开后从 12 色两行浮层中选择）或删除自定义分类。**删除分类会连同该分类下的卡片数据一起永久删除**：`Store::delete_category` 在同一事务中先删除 `items`（成员的 `item_id` 子查询）、再清理 `item_categories` 和 `categories`；设置 popover 同步把这些条目从内存 `PasteState` 中移除并清理全部成员映射，提示「已删除分类及其中的 N 条数据」。未归类和其他分类的条目不受影响。**分类很多时**：上方三个开关、清空历史、分类管理标题和底部状态固定；中间 `settings-category-scroll` 用 `flex_1 + min_h(0) + overflow_y_scroll` 独占剩余高度并滚动全部分类行，不再把整张设置内容一起滚走。分类超过 5 个时标题右侧显示「共 N 个 · 滚动查看更多」，窗口高度由 320 增到 480px。 |
| 置顶 | 搜索框未聚焦时 `Ctrl+P`；写库成功后再重排，置顶项在各自筛选结果的最前，并保持选中在原条目上。 |
| 删除 | 搜索框未聚焦时 `Ctrl+D`；不弹确认，删除后选中落到相邻一条。 |
| 回车复制 | `Enter`：把选中项写回多格式剪贴板。默认保持打开并在卡片区底部弹出绿色「复制成功」；开启「回车复制后关闭窗口」后，写入成功立即关闭面板。写入失败仍保留面板并显示错误提示。 |
| 预览详情 | `Ctrl+Enter`（搜索框聚焦时也生效）：打开当前选中条目的独立详情窗口，不写入剪贴板。与 `Enter` 分开处理，不再同效。 |
| 双击复制 | 与 `Enter` 共用 `copy_selected`：写回多格式剪贴板，默认保持打开并显示「复制成功」；开启关闭设置时复用 10ms 异步 App-context 关窗路径。 |
| 失焦 | 唤出后先显式调用 `window.activate_window()` 确保摘到前台焦点；`Overlay.was_active` 会跳过刚创建时“尚未激活”的失焦竞态并继续请求激活。真正激活过一次后，点击其他应用 / `Alt+Tab` 才触发自动关闭。 |
| 长历史 | 选中位置进入已加载列表末端 3 条以内时，后台按时间读取更早一页 100 条并去重合并。 |

### 搜索框与键盘路由

搜索未聚焦时，根节点用 `track_focus` 接收键盘 capture：方向键、组合键和初始字符输入都由 `handle_key_down` 处理。搜索展开后，gpui 输入框自带 `Ctrl+←/→` 的 `MoveToPreviousWord/MoveToNextWord` 绑定；我们在 `app/mod.rs` 的 `gpui_kit::init` 之后追加 `PastePanel > Input` 的 `PreviousCategory/NextCategory` 绑定覆盖它。GPUI 会先分发 binding action、再调用根 `capture_key_down`：修复前 action 与 capture 各切换一次分类，所以搜索框聚焦时按一次 `Ctrl+→` 会跳两格。现在 action handler 只在搜索框聚焦时切换并 `stop_propagation()`，根 capture 的 `Ctrl+←/→` 分支也加了 `!search_focused`，同一次按键只切换一次。分类改名 input 聚焦时 action handler 不消费（搜索未聚焦），保留按词移动光标的默认行为。

搜索框聚焦时，`handle_key_down` 在 Escape / Enter 处理后直接返回，其余按键完整交给 Input：`←/→`、`Home/End` 移动查询光标，`Delete` 删除查询字符，`Ctrl+D`、`Ctrl+P`、`Ctrl+1..9` 不再误触发卡片的删除、置顶或直选。搜索框未聚焦时，这些卡片快捷键照常使用；底部提示条已隐藏。

### 与视频相比的范围说明

- 已重做：底部悬浮暖色圆角窗口、彩色卡片头部/大预览、圆点分类、搜索框展开与分类收起、输入即搜、方向键浏览、复制 toast。
- 视频里的**搜索建议浮层**（例如 Link / Last week / Mail 的联想）依赖 macOS 上的应用/时间语料，当前数据模型没有这些来源，因此没有照搬；本版仍是输入后直接显示匹配的剪贴板卡片。
- 视频里的链接/图片是样例网页截图与样例图片；本应用只能使用本机剪贴板内容：图片用真实缩略图，链接用同色系的 URL 预览占位，不联网抓图。
- 视频里的分类（Useful Links、Important Notes 等）是演示账号的收藏分类；本应用默认只有一个「剪贴板」分类，并允许用最右侧加号新增自定义分类。自定义分类保存在 SQLite 的 `categories` 表（`color` 为 palette index 0–11），成员保存在 `item_categories`；「剪贴板」只显示未分类条目，点击加号只新建空分类，不复制任何当前条目，并在分类行显示改名输入框与颜色下拉按钮，点击按钮在浮层 popover 里选择 12 色之一，回车或失焦保存名称、选择颜色立即保存。用拖拽或右键「移动」把卡片归入分类；一个条目只属于一个自定义分类，`item_categories` 的旧归属在移动时清理，「剪贴板」列表里会立即移除已经归类的卡片。右键卡片还可打开「查看详情」独立窗口。右上角 `…` 打开独立的设置 popover 窗口，提供「启动监听」「失焦自动隐藏」等开关、分类重命名（编辑行也用相同的颜色下拉）与删除。**删除分类会连同该分类下的卡片条目一起永久删除**（事务内清理 `items`、`item_categories` 与 `categories`，并同步从内存列表移除），未归类和其他分类的数据保留。旧库的 `categories` 表缺少 `color` 列时迁移会加上该列，并按原 `id % 4` 写入初始 palette index。

## 工具箱窗口：小组件看板（2026-12-18）

- 固定窗口 `760×376` 逻辑像素，`is_resizable: false`，不可缩小、放大或最大化；上下左右外边距与卡片间距统一为 `12px`，卡片内部 padding 为 `10px`。窗口背景透明、根节点 `rounded(16px) + overflow_hidden()` 裁切；剪贴板外窗 `PANEL_RADIUS = 16`，设置 popover 也用 16px。窗口内的详情弹窗、右键菜单、颜色下拉浮层同样统一 `rounded(16px)`，所有窗口/浮层的圆角保持一致。
- 暖灰底（`#F4F1EA`）上的 **天气主导布局**：左上角是最大的天气卡（默认约 `434×190`），右侧上下排列 OCR / 密码管理两张小卡（约 `290×89`），底部并排剪贴板 / 截图（约 `362×150`）；上下左右外边距与卡片间距统一 `12px`。天气卡高度与右侧两张小卡高度之和对齐，底部两张卡等宽。
- 顶部是一条 `12px` 高的**空白拖拽区**（没有标题、图标，也没有窗口按钮）；操作反馈会在拖拽区中央短暂显示一行浅色提示（1.8 秒后消失）。窗口拿到过焦点后一旦失去焦点就直接调用 `remove_window()` 关闭。
- **天气** 卡片：后台线程请求 Open-Meteo 的**未来五天**预报（北京，`forecast_days=5`，`weather_code`、最高/最低温），显示今天 / 明天 / 后天 / 周几、天气图标、最高最低温与日期；正在加载显示「正在获取天气…」，失败显示错误与「点击刷新重试」。卡片内没有「刷新/设置」按钮，**单击整张天气卡**强制重新请求。`weather.rs` 维护应用常驻托盘期间的内存缓存：成功请求记录 `Instant`，TTL 30 分钟；工具箱每次重新创建时 `ensure_weather` 先取新鲜缓存并直接显示，过期或从未请求过才发网络请求。HTTP 客户端使用 `ureq`，自动读取代理环境变量。
- 剪贴板卡片（一张完整卡片）：头部是图标、标题、状态胶囊；中间只显示「历史/置顶数量」。**卡片内没有按钮**，单击整张卡片调用 `overlay::toggle` 打开剪贴板面板（暂停/启动监听与清空历史移到了剪贴板窗口的 `…` 设置 popover）。
- 截图 / OCR / 密码管理三张卡片使用等大的浅色渐变背景，头部是图标、名称和「开发中」徽标；**卡片内没有按钮**，单击整张卡片会显示对应功能的「仍在开发中」提示。
- 内边距收紧：看板左右/底部 `10px`，卡片之间 `10px`，卡片内部 `10px`；不再有分区标题或“更多小组件”之类文字。
- 窗口关闭：失焦后 `window.remove_window()` 只移除工具箱窗口，不结束进程；应用使用 `QuitMode::Explicit`，后台轮询、热键、托盘事件循环继续运行。
- 托盘“打开工具箱”：`show_toolbox_window` 先检查保存的窗口句柄；仍有效就调用 `activate_window()`，句柄已失效则清空后走 `open_toolbox_window` 重建。现在**双击系统托盘图标的左键**（`TrayIconEvent::DoubleClick`）会调用同一路径唤出工具箱窗口；托盘菜单「打开工具箱」保留。
- 实测：默认窗口截图 `968×479`（逻辑 `760×376`）——顶部没有文字和窗口按钮、只有 12px 空白拖拽条；左上大天气卡（约 `434×190`，比上一版高度减少约四分之一）、右侧上下 OCR / 密码管理（约 `290×89`）、底部并排剪贴板 / 截图（约 `362×150`）；天气卡实际显示 Open-Meteo 返回的北京五天预报（今天 `0°/-8°` 12-18、明天 `-1°/-8°` 12-19、后天 `0°/-10°` 12-20、周一 `2°/-9°` 12-21、周二 `1°/-9°` 12-22）。卡片内已无任何按钮：单击 OCR 卡显示「OCR 功能仍在开发中」的顶部提示，单击剪贴板卡打开剪贴板窗口；窗口 `is_resizable=false`，上下左右外边距与卡片间距均为 12px。单实例验收：聚焦工具箱后单击剪贴板卡，工具箱窗口立即失焦关闭，进程继续运行且只显示剪贴板窗口。截图见 `docs/screenshots/toolbox-widgets.png`。

## 状态与数据

- `PasteState` 只拥有视图状态：`items`、`previews`、`thumbs`、`selected`、`query`、`filter`、`has_more`。
- 预览文本在重置/重排时计算一次；缩略图在首次需要时解码，缓存上限 256 项，坏图同样缓存为 `None`。
- 置顶是 `ClipItem.pinned: bool`，对应 SQLite 的 `pinned INTEGER NOT NULL DEFAULT 0`。旧库启动时由 `Store::open` 补列，不丢历史。
- `NewClip.source_app: Option<String>` 与 `ClipItem.source_app: Option<String>` 对应 SQLite `items.source_app TEXT`。`Store::open` 用 `PRAGMA table_info(items)` 检测缺失列并原地 `ALTER TABLE` 添加，`user_version` 升到 6，历史记录保持 NULL。`upsert` 插入时写入来源；重复内容再次复制时 `UPDATE ... source_app = COALESCE(?new, source_app)`，已知来源更新为新复制来源，未知来源（包括本程序写回时检测到自己的窗口）不覆盖上次识别结果。
- 排序键：`pinned DESC, ts DESC, id DESC`。存储层仍按时间分页，内存里按置顶优先排序。

## 动画与反馈

- **面板入场**：窗口根节点 `clipboard-panel-in`，220ms 淡入并从下向上滑入 18px。
- **顶部栏**：`clipboard-header-<hash>`，170ms 淡入；hash 包含筛选、当前分类、搜索态、全部分类的 id / 名称 / 颜色，所以切换分类/筛选、展开或收起搜索、分类改名、改色时顶部栏重播。搜索框内持续输入文字不会重播（只看搜索是否激活）。
- **卡片区**：`clipboard-content-<hash>`，160ms 淡入上滑 5px；hash 包含筛选、当前分类、查询词、可见卡片 id 的顺序和置顶状态（新增、删除、移动、置顶都会换成新内容淡入）。卡片自身另有 `clip-card-selection-{id}-{variant}-{selected}` 的 190ms 选择脉冲：只把蓝色光晕从 blur 18→28px / spread 3→5px 再收回，不改变卡片的 relative top。卡片轨道高度等于卡片高度且是横向滚动容器，之前用 `top: -3.5px` 上抬会让被选中卡片顶部越过滚动容器边界被裁掉一块，现改为纯阴影动画。
- **反馈条**：toast 的 210ms 淡入 + 从下向上滑入 8px 包在内部胶囊上，外层保持 absolute bottom 8px，不会挤压卡片列表；动画 id 使用 `toast_epoch`，连续复制会重新播放。
- **浮层**：右键主菜单/移动列表用 `item_id + show_move + x + y` 作为 140ms 淡入的 key，切换主菜单和移动列表也重播；头部与设置里的颜色下拉同样用分类 id/坐标 key 做 140ms 淡入。这些浮层本身是 absolute，动画只改 opacity，避免 `relative()` 覆盖绝对定位导致布局跳动。
- **独立窗口**：设置 popover 210ms 淡入上滑 10px，窗口内分类行列表用分类 id/名称/颜色及编辑目标做 hash，160ms 淡入上滑 4px；详情窗口 220ms 淡入上滑 12px。GPUI 的 `with_animation` 同时遵循系统 reduce-motion 设置。

## 拆分与职责

| 模块 | 职责 |
| --- | --- |
| `app/` | `run()` 装配窗口、热键、托盘、事件桥；`tray.rs` 只管托盘，`dev.rs` 集中 debug-only 验收开关 |
| `clipboard.rs` | 稳定采样（80ms 两次一致才入库）与格式归一，不碰 UI |
| `store.rs` | SQLite 建表、迁移、去重 upsert、置顶、删除、分页 |
| `overlay.rs` | 底部居中窗口几何/显隐；不写卡片或样式 |
| `paste/mod.rs` | 根实体 `PasteRoot`、根/输入框焦点句柄、搜索订阅、输入事件同步到 `PasteState` |
| `paste/layout.rs` | 底部悬浮窗口/头部/卡片的尺寸与宽度自适应基准 |
| `paste/model.rs` | 无 GPUI 副作用的纯状态与纯函数，单测集中在这里 |
| `paste/actions.rs` | 所有会改状态或产生系统副作用的事：键盘路由、搜索展开/聚焦/清空、置顶、删除、粘贴、加载更早一页 |
| `paste/view.rs` | 从共享状态取只读快照，编排 header / rail（底部提示条已移除），按需叠加浮动 toast 和右键菜单，并给内容切换加淡入上滑动画；`components/detail_dialog.rs` 的 `DetailWindow` 是独立详情窗口视图 |
| `paste/components/*` | 可独立阅读的视觉组件，每个文件只关心自己的布局和样式 |
| `acrylic.rs` | Windows 窗口的半透明与深色归属：`WS_EX_LAYERED` + `SetLayeredWindowAttributes` 兜底（四个顶层窗口共用；macOS 为 no-op，交给 GPUI 的 `Blurred`） |
| `ui/theme.rs` | 深色透明亚克力令牌、卡片头部色板、渐变与输入光标/选区颜色 |
| `ui/widgets.rs` | 可复用的小组件构造器，避免重复写图标、次按钮逻辑 |

### 锁与 IO 约束

`PasteRoot`、`Overlay` 是独立于视图存活的 `Arc<Mutex<...>>`。约定是：**先短锁取出副本，释放后再访问 Store 或系统剪贴板**；不在持有 overlay 锁期间执行 IO 或触发 UI 实体的 notify，避免和 100ms 事件桥、轮询线程发生锁顺序问题。复制写回失败时只显示错误 toast 并保持面板打开，方便直接重试。

### 剪贴板访问的串行化

Windows 的剪贴板同一时刻只能由一个线程安全地操作。后台轮询每 300ms 用 `arboard::Clipboard` 读取一次，如果面板此时正在 `clipboard.set().image(...)`，两者并发会出现 `SetClipboardData failed with error: 线程没有打开的剪贴板 (os error 1418)`。`clipboard::lock_clipboard()` 提供一个进程级 `Mutex<()>`：轮询的 `sample_locked`（每次 sample 内部）和 `write_item_to_clipboard`（图片/文本写回）都先获取这把锁，再打开和操作剪贴板。写回失败仍走原有红色 toast；成功写回后下一次轮询会采样到同一内容，按已有去重逻辑只更新时间而不产生重复卡片。

## 验证

- `cargo test`：32 个单元测试（剪贴板采样/去重/CF_HTML、置顶持久化、单条删除、旧库迁移、排序、筛选与搜索组合、分类循环、删除后的相邻选中、分类及其成员与颜色持久化、未分类收件箱移动、设置持久化、天气缓存 TTL、底部窗口几何等）。
- 真实窗口验收（隔离数据库 + debug 开关，5 条预置数据）：窗口在屏幕底部居中，截图尺寸 `1898×354`（逻辑宽 1504、高 276），底边距离屏幕底部 10px；初始为暖色圆角面板，200×180 卡片等宽铺满一行（7 张，无残缺），卡片左上/右上角已是圆弧，右下角不再有位置计数，底部快捷键提示条已隐藏；分类胶囊高 30px，分类栏到卡片上间距 8px（下边距 30px）；`→` 逐条切换选中卡片，`Ctrl+→` 切到「文本」筛选，`Ctrl+←` 回到剪贴板，窗口宽度保持不变；按 `d` 展开 292×44 搜索框、分类收起为圆点并即时筛出链接；点击最右侧加号后，新分类标签进入行内改名并全选「新分类」，列表立即变为空并显示「这个分类还是空的 / 把剪贴板卡片拖到分类名称上，或右键卡片选择「移动」把它放进来」；SQLite 中新分类存在但 `item_categories` 没有成员。按回车保存名称后，拖拽卡片到分类名称或右键移动都会写入唯一的目标分类归属；右键卡片可打开「查看详情 / 移动」菜单，详情弹窗显示完整文本或图片；`Esc` 先关闭菜单或弹窗。开启失焦自动关闭做聚焦回归：自动唤出后 1.6 秒窗口仍在，Win32 `GetForegroundWindow` 返回的正是剪贴板窗口，说明打开时确实把焦点交给了它。
- 图片回写回归（隔离数据库，从真实记录复制的 1920×361 / 1882×359 RGBA PNG，开启后台轮询）：轮询运行时在图片卡按 `Enter` 不再出现 1418 错误，连续两次均显示绿色「复制成功」；修复前同一路径可稳定复现红色 `SetClipboardData ... os error 1418`。同一截图放大后确认图片卡左下/右下角已是圆弧。
- 天气 + 设置 popover 验收：默认工具箱为固定 `760×376`（物理截图 `968×479`），无标题/窗口按钮；左侧大天气卡（约 `434×190`）、右侧上下 OCR / 密码管理（约 `290×89`）、底部并排剪贴板 / 截图（约 `362×150`）。天气卡实际请求 Open-Meteo 并显示北京五天预报（今天 `0°/-8°`、明天 `-1°/-8°`、后天 `0°/-10°`、周一 `2°/-9°`、周二 `1°/-9°`）。剪贴板右上角 `…` 打开一个独立透明 popover 窗口（物理截图 `468×409`、逻辑 360×320，且实际位于剪贴板窗口上方而不是被其裁切）；内含「启动监听」「失焦自动隐藏」「回车复制后关闭窗口」开关、清空历史与分类管理列表；在 popover 里关闭「启动监听」后，工具箱剪贴板卡片同步变成「已暂停 / 启动监听」，重新打开后恢复「监听中 / 暂停监听」；Esc 只关闭 popover，剪贴板窗口继续存在。
- 单分类 / 溢出 / 半透明回归：默认只显示蓝底白字的「剪贴板」胶囊；向预览库插入 24 个自定义分类后，只有自定义分类条在中间横向滚动，搜索按钮与「剪贴板」标签始终固定在左侧、`+` 与 `…` 固定在右侧（点击/新增会用 `scroll_to_item` 把当前分类滚入视野）；选中的卡片是 3px 蓝色描边加柔光。半透明由 `acrylic.rs` 的 `WS_EX_LAYERED` + `SetLayeredWindowAttributes(alpha=190)` 实现；直接抓取合成后的屏幕时，原本不透明的背景像素会混入后面窗口的内容（能看到桌面/后台窗口文字）。
- 颜色下拉验收：点击 `+` 后行内编辑器只显示一个「当前圆点 + 向下箭头」按钮；点击后浮层出现在按钮下方，以六列两行展开全部 12 个色点（绿 / 红 / 橙 / 蓝 / 紫 / 青绿 / 粉 / 黄 / 靛 / 青柠 / 天蓝 / 灰蓝），选择带选中勾的颜色会更新 `categories.color`，名称输入框仍保持编辑焦点，按回车可保存名称。设置 popover 的编辑行同样显示颜色下拉按钮，展开后浮层翻到按钮上方；选择蓝色后当前色点立即变蓝、浮层关闭、`categories.color` 变为 3，且消息显示「已更新分类颜色」。按 Esc 只关闭颜色浮层，设置 popover 仍保持打开。单测同时校验颜色更新与重开数据库后的持久化。
- 回车关闭设置：popover 第三行显示「回车复制后关闭窗口」开关，打开后 `settings` 表写入 `enter_closes_window = 1`；`overlay_state` 启动时读取该值（单测覆盖）。此功能依赖 `copy_selected` 的成功分支；复制失败仍显示错误 toast 并保持打开。窗口关闭不能在该按键 capture 回调里直接调用 `overlay::close`（会清掉 `Overlay.window` 状态但 `remove_window` 失败，留下僵尸窗口并让后续设置 popover 打不开），因此 `copy_selected`（以及空闲时的 Esc 关闭）改为 10ms 后在 `AsyncApp::update` 的 App 上下文里关闭。实测：开启后按 Enter 能写回剪贴板并移除剪贴板窗口；重新从工具箱打开后 `…` 能正常弹出设置窗口并点击关闭，Esc 也能正常关闭剪贴板窗口。
- 天气缓存：`cached_beijing()` 只返回 TTL（30 分钟）内的报告，`fetch_beijing()` 成功后才写入带 `Instant` 的全局缓存；`Toolbox::ensure_weather` 在窗口重建时走缓存分支，点击天气卡仍走强制刷新。单测验证了新鲜条目返回 `Some`、超过 TTL 返回 `None`；`cargo test` 共 37 项通过。
- 来源应用验收：隔离数据库预置 3 张带来源的卡片，Chrome 卡片头部显示「刚刚 · Chrome」，微信卡片显示「1 分钟前 · 微信」，无来源旧卡片只显示时间（见 `clipboard-overlay-source-app.png`）。开启真实轮询后，由独立的 PowerShell 进程写入 `SOURCE-APP-PROBE-20261218`，1.2 秒内新条目落库，`source_app = 'PowerShell'`，面板头部同步显示「刚刚 · PowerShell」；同时由旧记录校验 `source_app` 为 NULL 时布局正常。`open_migrates_v1_table_without_losing_history` 覆盖旧表补列与旧记录 NULL，`source_app_is_persisted_and_preserved_for_unknown_duplicates` 覆盖来源更新/未知不覆盖逻辑。
- 操作动画验收：按 `→` 切换选中卡片时新选中卡片播放蓝色光晕脉冲（不再上抬位移，卡片顶部不会被滚动容器裁切）；按 Enter 复制时 toast 淡入上滑且四张卡片仍保持完整高度（修复了把 `relative().top` 套到 absolute toast 上导致列表被挤压的问题）；按 `c` 展开搜索和按两次 Esc 收起时顶部栏与卡片区正常过渡，搜索输入仍可编辑；右键菜单和「移动」子菜单仍出现在原坐标；Ctrl+Enter 打开的详情窗口保持 760×560、可拖动且正常关闭。
- 卡片移动与详情验收：5 条预置数据时点 `+` 新建分类，界面显示空分类占位且 SQLite 中该分类没有 `item_categories` 成员；把卡片拖到分类名称后写入对应成员，拖到「剪贴板」会清除自定义归属。新增验收：在「剪贴板」视图拖动卡片时，鼠标下跟随的是与真实卡片同尺寸、同内容、同选中描边的整张卡片预览（见 `clipboard-card-drag.png`）；松手移到「新分类」后，当前「剪贴板」列表从 4 张变为 3 张（被拖的那张立即消失），SQLite 中该条目的旧归属被清理并只剩 `(1, 1)` 这一条目标归属。右键第一张卡片显示「查看详情 / 移动 / 删除」菜单；点「查看详情」改为新开独立详情窗口，显示「文本 · 1 分钟前 · 408 字符」及完整可滚动正文（新截图 `clipboard-card-detail.png`）；右键 →「移动」显示包含「剪贴板」和自定义分类的选择列表。右键 →「删除」后菜单关闭，当前列表从 3 张变为 2 张，SQLite 中该条目已不存在。模型测试 `moved_item_leaves_clipboard_inbox_and_enters_target_category` 覆盖默认收件箱从 2 张变 1 张、目标分类出现该条目、移回剪贴板后重新出现。
- 独立详情窗口验收：右键「查看详情」或选中卡片按 `Ctrl+Enter` 后窗口列表新增第三个顶层窗口，客户区 `760×560`（CUA 含透明边框的窗口范围 `968×709`），位于屏幕居中；底层剪贴板窗口仍然保留，详情打开时不触发失焦关闭。窗口内是 `条目详情` 标题、关闭 X、类型/时间/字数元信息、可滚动正文和底部「拖动标题栏移动 · 按 Esc 或点击右上角关闭」提示；独立窗口使用与其它窗口一致的 16px 原生圆角。窗口 `is_movable: true` 且标题区域使用 `WindowControlArea::Drag`，拖动后窗口位置从 `(476,186)` 变为 `(488,158)`。Ctrl+Enter 预览前后剪贴板哨兵值不变；关闭详情后普通 Enter 仍复制成功并显示绿色 toast。详情失去焦点时由事件桥关闭并重新激活剪贴板窗口（可在设置/关闭后回到剪贴板继续操作）。
- 窗口圆角验收：所有顶层窗口及窗口内浮层统一为 16px：工具箱根视图 `rounded(16px)` 且窗口背景透明，剪贴板 `PANEL_RADIUS = 16`，设置 popover 外框 16px，独立详情窗口也在创建时 `apply_rounded(window, 16.)`；右键菜单和颜色下拉的圆角也改为 16px。原生 `SetWindowRgn` 的半径同步改为 16px。仅靠透明的 GPUI 根视图时，窗口四个角仍会露出白色窗口背景；`window_shape::apply_rounded` 为 toolbox / 剪贴板 / 设置 / 详情四个 HWND 调用 `CreateRoundRectRgn + SetWindowRgn`，并在 Windows 因首次 `SetWindowRgn` 添加隐形非客户边框后重新按 `GetClientRect + ClientToScreen` 计算偏移并二次裁切。这样原生圆角区域与内容根视图完全重合，不再有白色环：实测对角线上首个不透明像素直接是 content 颜色（SHELL / PANEL / CARD_BODY），不是白色。客户区仍是 `760×376`、`1504×276`、`360×320`，详情客户区为 `600×400`；截图的 HWND 范围包含透明隐形边框为 `968×479`、`1898×354`、`468×409`，标题、按钮与卡片布局都完整落在新的圆角内。
- 拖拽投放高亮验收：拖动卡片到「新分类」标签上方时，整卡预览位于指针下方 12px，分类标签不被遮挡；标签立即变为浅蓝底、2px 蓝色描边并出现光晕（当前标签则为蓝底白边），正文仍保持可读的深色文字（见 `clipboard-card-drag-hover.png`）。松手后条目移入分类，当前「剪贴板」列表最后一张也消失并显示「剪贴板里没有未分类内容」的空状态；搜索态的「剪贴板」圆点和自定义分类圆点也补上了 `on_drop` 与相同的 `.drag_over::<CardDrag>` 反馈。
- 圆角与快捷键回归：剪贴板外窗 `PANEL_RADIUS` 统一为 16px 后，原生圆角区域同步缩小并与内容边缘无白边；截图 `clipboard-overlay-main.png` 已更新。搜索框聚焦时按一次 `Ctrl+→`，从「剪贴板」只前进一步到「新分类」（显示空分类占位），不再因 action + capture 双重处理而跳两格；分类改名输入里不再切分类，搜索输入里 `←/→/Home/End/Delete/Ctrl+D/Ctrl+P` 交还给文本编辑，退出搜索后卡片快捷键恢复。双击首张卡片后，面板保持打开并显示绿色「复制成功」，剪贴板内容从哨兵值变成该卡片文本 `DOUBLE-CLICK-COPY-CHECK`；双击与 Enter 共用复制路径，复制后是否关窗由设置决定，并已移除旧的自动 Ctrl+V 粘贴路径和 enigo 依赖。
- 多分类右键菜单验收：预置 26 个长名称分类后打开右键菜单 →「移动」，菜单宽度 228px、总高度被窗口高度约束在 338px 内，不再从底部被截断；顶部显示「移动到分类 · 27 个」和「滚动查看更多」，「剪贴板」固定在滚动区外。用滚轮在自定义分类区内滚动后能看到分类 19–26，点击分类 26 成功把卡片移入并让 `item_categories` 变为 `(26, 1)`（见 `clipboard-card-move-menu.png` 与 `clipboard-card-move-menu-scrolled.png`）。
- 设置弹窗多分类验收：预置 22 个长名称分类后打开设置 popover，窗口尺寸从 CUA 的 `468×409` 变成 `468×609`（逻辑 `360×480`）；首屏完整显示分类 01–06，第 07 行在底部滚动区边缘，上方开关/清空历史/分类管理标题、底部状态条均保持固定，标题右侧显示「共 22 个 · 滚动查看更多」。在分类列表内滚轮滚动后首行从分类 01 变为分类 02（截图 `category-settings-many-scrolled.png`），设置区未移动，说明滚动只作用于 `settings-category-scroll` 列表。
- 分类级联删除验收：隔离数据库预置 4 张卡片，其中 2 张属于「工作」、1 张属于「生活」、1 张未分类；在设置 popover 点「工作」的「删除」后，界面即时显示「已删除分类及其中的 2 条数据」（见 `category-delete-cascade.png`）。SQLite 断言只剩 `items` 的 ID 1、4，`categories` 只剩 ID 2「生活」，`item_categories` 只剩 `(2, 4)`；`Store::delete_category` 现在在同一事务中删除成员条目、成员关系和分类，并对未知分类返回 `None`，新单测 `deleting_category_also_deletes_its_member_items` 与 `removing_items_clears_category_members_and_keeps_surviving_selection` 覆盖数据库级联及内存列表/选中项更新。
- 卡片区留白、顶栏高度与可选文本验收：预置 7 张卡片后，顶部栏 42px（36px 内容区 + 6px 上边距，搜索框 `292×32`，搜索态截图确认占位与图标不裁切），卡片区域左右留白 20px、上 18px、下 42px；卡片顶部相对窗口顶为 y=60，toast 区域与卡片不重叠。7 张 200×180 卡片在 10px 间距下仍完整显示一行（见更新后的 `clipboard-overlay-main.png`，逻辑窗口高 282）。详情正文改为 `SelectableText` 后，鼠标拖过文字出现蓝色选区（`clipboard-card-detail-selection.png`）；`gpui_kit::open_window` 已自动包裹 `Root`（内含 `TextSelectionLayer` 并绑定 `ctrl-c → Copy`），窗口自身的按键处理只消费 Esc，Ctrl+C 会由 Root 将 `TextSelection::selected_text` 写入剪贴板。
- 全窗口深色半透明验收：`PANEL = 0x15161AB8`、工具箱 `SHELL = 0x15161AB8`、`WINDOW_SURFACE = 0x181920CC`、卡片/菜单 `CARD_BODY = 0x1B1C20E6`，搜索框 `0xFFFFFF14`、普通按钮 `0xFFFFFF1F`、选中胶囊 `0xFFFFFF29`，`ThemeMode::Dark`。四个顶层窗口都调用 `acrylic::apply`（`WS_EX_LAYERED` + `SetLayeredWindowAttributes`，alpha=190）且窗口选项为 `WindowBackgroundAppearance::Blurred`。在预览进程里用系统屏幕抓图核验：之前不透明的窗口背景现在会透出后面的 Excel/工具窗口（清晰半透明，非模糊）；`DwmSetWindowAttribute` 写 `DWMWA_SYSTEMBACKDROP_TYPE=3` 在该机器上无效，已确认不再走这条失败路线。macOS 的 GPUI `Blurred` 走 `NSVisualEffectView`，尚未实机验证（见 `cross-platform.md`）。
- 新自动子类型验收：隔离数据库预置 `#FF5733`、`hello@example.com`、`+86 138-0013-8000`、`C:\\Users\\me\\projects\\gpui-hello\\README.md`、`{"theme":"dark","n":2}` 和普通文本 6 条；卡片依次显示「颜色 / 邮箱 / 电话 / 路径 / JSON / 文本」类型名，带专属图标与紫 / 天蓝 / 绿 / 灰蓝 / 粉 / 黄配色（见 `clipboard-overlay-smart-kinds.png`）。新增单测 `automatic_kinds_recognize_color_email_phone_path_and_json` 覆盖正例、`automatic_kinds_reject_partial_or_ambiguous_text` 覆盖句子中的片段、短 hex、缺 TLD 的邮箱、少于 7 位数字和非整段 JSON 等负例。
- 截图见 `docs/screenshots/clipboard-overlay-main.png`、`clipboard-overlay-search.png`、`clipboard-overlay-copy-success.png`、`clipboard-overlay-source-app.png`、`clipboard-overlay-smart-kinds.png`、`category-color-dropdown.png`、`category-color-dropdown-settings.png`、`clipboard-overlay-many-categories.png`、`category-settings.png`、`category-settings-many.png`、`category-settings-many-scrolled.png`、`category-delete-cascade.png`、`clipboard-card-context-menu.png`、`clipboard-card-move-menu.png`、`clipboard-card-move-menu-scrolled.png`、`clipboard-card-detail.png`、`clipboard-card-detail-selection.png`、`clipboard-card-drag.png`、`clipboard-card-drag-hover.png`、`toolbox-widgets.png`。

> 自动化截图使用 debug-only 的普通顶层窗口开关（让 CUA 能列出工具浮窗）；生产运行的窗口类型仍是 `WindowKind::PopUp`（Windows 上 WS_EX_TOOLWINDOW | WS_EX_TOPMOST），失焦自动关闭没有被关闭。
