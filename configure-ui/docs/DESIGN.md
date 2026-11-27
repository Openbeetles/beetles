# Beetle OS 配置页 · 设计约束

本文档面向**参与配置页 UI 开发与样式修改的开发者**，约定视觉与布局的单源（Token 化）及必须遵守的约束，避免硬编码色值、失控阴影、脏材质混色与重边框。产品与设计说明见本目录上级 README。

## 项目定位

- **产品**：**Beetle OS**（固件侧项目名可仍为 beetle / 甲壳虫，配置页对用户的系统语义统一为 **Beetle OS**）配置前端，用于连接设备后配置 WiFi、LLM、通道（飞书/钉钉/企微/QQ/Telegram）、系统与技能等。
- **风格**：**iOS 风格毛玻璃（Frosted Glass）**—— 清透、轻盈、现代，偏工具型与可信赖感。卡片与面板为半透明玻璃材质，背景光晕透过玻璃可见；壳层采用 **桌面 OS 隐喻**：顶栏为半透明标题栏、**底部任务栏** 承载主导航。目标是 **干净的玻璃壳层**：材质通透、阴影轻盈、色调明亮。详见下文「Shell 布局」与「毛玻璃设计语言」。

## Token 化（单源）

**禁止在组件、theme 的 styleOverrides 内硬编码色值、圆角、动效时长、焦点环尺寸等。** 单源来自：

- **颜色 / 语义**：`src/config/themeTokens.ts` 的 `ThemeTokens`（per mode × brand），通过 `createAppTheme` 注入到 `:root` 的 `--background`、`--foreground`、`--primary`、`--border`、`--muted`、`--card`、`--surface`、`--primary-soft`、`--primary-fg`、`--accent`、`--border-subtle`、`--overlay`、`--backdrop-overlay`、`--glass-blur`、`--shell-chrome-blur`（壳层磨砂 blur，固定 **20px**）、`--shadow-shell-start-flyout`（开始菜单：`none`）、`--transition-duration`、`--foreground-soft` 等。顶栏/任务栏 **`--shadow-shell-titlebar` / `--shadow-shell-taskbar` 为 `none`**，不靠外投阴影分层。
- **毛玻璃专用 token**（由 `appTheme` 按 mode/brand 动态注入，不得硬编码替代）：
  - `--card-glass`：卡片/面板磨砂亚克力底色（浅色约 82% 不透明白、深色约 80% 深色底，兼顾背景通透与文字可读性）
  - `--dialog-glass`：OS 窗口弹窗与浮层高可读亚克力底色（浅色 94%、深色 92%，消除弹窗下层文字叠影）
  - `--card-glass-border`：玻璃高光描边（浅色 `rgba(255,255,255,0.72)`，深色细亮边）
  - `--card-glass-shadow`：轻量阴影栈（3 层：远距漫射 + 中距承托 + 顶缘内高光）
- **文字色阶（文案/辅助信息必读）**：`:root` 同时提供 **`--text-primary`、`--text-secondary`、`--text-tertiary`**，与 `foreground` / `foreground-soft` / `muted` 对齐。页面与组件中的**正文层级、说明、helper、次要标签**应优先使用 **`var(--text-*)`** 或 `src/theme/panelStyles.ts` 中的 **`TEXT_*_SX` 预设**（如 `TEXT_BODY_TERTIARY_SX`、`TEXT_SECTION_TITLE_SX`），避免在业务代码里散落 `fontSize`/`color`。**不要用 `var(--muted)` 充当「第三级文案」的长期口径**（该变量仍服务于 palette / 旧引用；新代码以 `--text-tertiary` 为准）。
- **布局 / 动效**：`themeTokens.ts` 的 `LAYOUT_TOKENS`（`radiusControl`、`radiusCard`、`radiusChip`、`easeEmphasized`、`easeOutSmooth`、`durationImageHoverMs`、按钮高度、padding 等），并注入 `:root` 的 `--radius-control`、`--radius-card`、`--radius-chip`、`--ease-emphasized`、`--ease-out-smooth`、`--focus-ring-width`、`--focus-ring-offset`。
- **宽度**：`src/config/layout.ts` 的 `CONTENT_MAX_WIDTH`、`SETTINGS_DRAWER_WIDTH`、`TASKBAR_HEIGHT` 等，与 theme breakpoints 一致。

组件与 theme 中一律使用 `var(--xxx)` 或从 token/常量引用，不写死 `#hex`、`12px`、`200ms` 等（除 token 定义文件本身）。

## 毛玻璃设计语言（必须遵守，禁止回退）

当前全站采用 **iOS 风格毛玻璃（Frosted Glass）** 设计语言。以下为强制规范：

### 卡片与面板材质

- **仪表盘卡**（`DASHBOARD_CARD_SURFACE_SX`）和**配置面板**（`CONFIG_PANEL_SX`）的材质三要素：
  1. `bgcolor: "var(--card-glass)"` — 半透明底色
  2. `border: "1px solid var(--card-glass-border)"` — 玻璃高光描边
  3. `backdropFilter: "blur(40px) saturate(1.8)"` + `WebkitBackdropFilter` 同值
  - **禁止**将 bgcolor 改回 `var(--card)` 实色；**禁止**移除或降低 `backdropFilter`

- **表单二级模块**（`FORM_SECTION_MODULE_SX`）为轻量玻璃（`blur(20px)`）；其内部的 header（`FORM_SECTION_MODULE_HEADER_SX`）和 body（`FORM_SECTION_MODULE_BODY_SX`）必须保持透明背景，**禁止**恢复实色 `var(--card)` 背景。

- **弹窗**（`MuiDialog`）、**下拉菜单**（`MuiMenu`）、**Popover** 统一毛玻璃（`blur(36–40px)`），禁止回退实色。

### 卡片内 Chip / 数值块（`DASHBOARD_INSET_WELL_BG`）

- 底色必须用 **白色叠加**：`color-mix(in srgb, #fff XX%, transparent)`
- **严禁**用 `var(--foreground)` 混色——深色 foreground 在浅色玻璃面上产生明显灰块

### Shell Chrome

- 顶栏背景透明度约 **62%**，任务栏约 **70%**；`--shell-chrome-blur` = **20px**
- **禁止**提高透明度至 90% 以上（否则失去毛玻璃感）

### 背景与颜色基调

- 浅色页面背景为近白带极淡蓝调（`#f2f7fb`），保证光晕透视效果
- `--form-group-well`、`--divider-row`、`--outlined-border-*` 保持低混色量（≤10%），避免灰感渗透
- `--border` 系列颜色必须保持当前轻量值，不得加深

## 视觉原则

### 必须遵守

- **清透轻盈**：整体基调接近 iOS，颜色层次靠透明度和模糊，而非厚重描边与实色堆叠
- **精致**：细节克制，间距与字号统一，动效引用 `var(--transition-duration)` 或 `LAYOUT_TOKENS`
- **阴影轻量化**：用 `--card-glass-shadow`（3 层轻影），禁止恢复大面积脏灰糊影
- **禁止重边框**：分割用 `var(--border)` / `var(--border-subtle)` 的细线，不写死色值

### 推荐做法

- 颜色只用 `var(--primary)`、`var(--card-glass)`、`var(--border)` 等 token；圆角用 `var(--radius-control)` / `var(--radius-card)`；动效用 `var(--transition-duration)`、`var(--ease-emphasized)` 等
- 导航与主体宽度用 `Container maxWidth="lg"`（即 `CONTENT_MAX_WIDTH`）

## 排版与表单（与「系统设置」一致）

- **页级纵向节奏**：配置页根容器优先使用 `PAGE_STACK_OUTER_SX` / `PAGE_SCROLL_STACK_SX`（`src/theme/panelStyles.ts`），**gap** 引用 **`LAYOUT_TOKENS.spacingPageStack`** 等同源常量，避免页面根上手写零散 `gap`。
- **区块内间距**：小节之间、表单项之间使用 **`LAYOUT_TOKENS`** 中的 **`spacingSectionStack`、`spacingFormFields`** 等，与 `SettingsSection` / `SettingsRow` 节奏一致。
- **Settings 行**：`SettingsRow` **始终纵向**（标签在上、控件在下）；**说明/helper 不要用窄 `maxWidth`/`ch` 人为过早换行**，保持与正文同宽或自然换行。
- **表单布局**：**禁止**为「留白」而做左右分栏拉空一栏；字段矩阵统一使用 `FormGrid`，禁止页面自定义 `fieldGridSx` / `gridTemplateColumns` 复制品。需要分组时用 `SettingsSection`、`FormSectionSub`、`FormSectionSubCollapsible`、`FormFieldStack` 等现有结构，而不是空列。
- **二元设置行**：Switch / Checkbox 这类二元设置优先使用 `FormSwitchRow`，保持标题、说明与控件在同一基线；不要直接把裸 `FormControlLabel` 散落在复杂表单里。
- **表单视觉基线**：表单面板使用 **毛玻璃材质**（`CONFIG_PANEL_SX`），内部二级模块头与正文保持透明，让玻璃贯穿。禁止使用旧式实色奶油卡片、过大圆角、多嵌套光泽。
- **卡片**：仪表盘卡使用 `DASHBOARD_CARD_SURFACE_SX`（`--card-glass` + `blur(40px)`），配置面板使用 `CONFIG_PANEL_SX`（`--card-glass` + `blur(32px)`）；**禁止**使用 `--os3d-content-plate-stack` 替代玻璃材质、禁止恢复实色 `var(--card)` 背景。

## Shell 布局（真桌面多窗口 OS 架构）

- **底层桌面画布与实用微件套件（`Layout` + `QuartzClockWidget` + `DesktopWidgets` + `DesktopSpotlightBar` + `DesktopContextMenu`）**：底层为动态氛围光晕壁纸；右侧常驻 **Braun 工业风精工石英钟表盘**（纯矢量 60 分刻表盘、红针跳秒、星期日期与真实 `wall_clock_trusted` 校时状态）及 **硬件生命体征环**（真实 Flash 占用环形图 + SRAM/PSRAM/压力等级，100% 取自 `/api/health` 与 `/api/resource`，严禁任何虚假度量）；空桌面中央悬浮 **Spotlight 快捷指令框**（或全局 `⌘K` / `Ctrl+K` 唤出，支持回车直发 AI 流式对话及关键词秒跳设置分区）；桌面空白处右键唤出原生毛玻璃快捷菜单。上述桌面微件与指令框均支持在「系统配置 → 程序坞与托盘」中独立开关。
- **四大桌面系统风格一键切换（`OsPresetCards` + `osPreset`）**：「系统配置 → 外观」移除低价值光晕动效开关，改为上置拟物 3D 图标、下置系统名称的四宫格快速切换（`Beetle OS` / `Windows` / `Mac OS` / `Ubuntu`）。切换不仅联动主题色与 Dock 方位，还同步切换整套桌面窗口语汇：
  - `Beetle OS` / `Mac OS`：顶部 34px 状态菜单栏 + 底部悬浮毛玻璃程序坞（悬停放大）+ 窗口左侧红黄绿灯控制钮。
  - `Windows`：隐藏顶部菜单栏，底部全宽贴边 Windows 11 任务栏（居中四宫格开始菜单 + 应用胶囊指示条 + 右下角 WiFi/负载/双行日期时间系统托盘）+ 窗口右上角矩形 `— □ ×` 控制钮（关闭悬停红底）与 `10px` 云母圆角。
  - `Ubuntu`：GNOME 顶栏（左侧活动胶囊 + 居中时钟 + 右侧状态区）+ 左侧全高贴边常驻 Dash 栏（橙色激活点 + 底部电源锚点）+ 窗口右上角 Yaru 橙红圆钮。
  - **四套原生窗口动效物理（`useOsWindowMotion` + `osWindowAnimations.css`）**：实时追踪对应程序坞图标坐标（`--dock-dx` / `--dock-dy`），按当前系统预设自动切换双向打开/最小化回坞/还原/关闭曲线——`Mac OS` 采用双阶段透视漏斗形变 **神奇效果（Genie Effect）**；`Beetle OS` 采用神灯漏斗叠加微回弹磁吸曲线；`Windows` 采用 WinUI 3 `fast-out-slow-in` 抬升与底栏精准吸附；`Ubuntu` 采用 GNOME Mutter 左侧 Dash 横向缩放弹射。动画静止后自动卸载 `transform` 合成层以保持文字锐度与毛玻璃模糊；最小化窗口保活 DOM 不丢滚动与草稿状态。
- **清新净白输入面（`--input-surface`）**：浅色模式下所有输入框与下拉框统一采用高透净白填充（`rgba(255, 255, 255, 0.96)`）配清透冰蓝细边（`--outlined-border-rest`），**严禁**使用深灰黑透明叠加（`rgba(15, 23, 42, ...)`）与泥灰内凹重阴影造成界面发脏；分段控制器底槽（`--input-idle-well`）同样采用清透冷白蓝（`rgba(236, 242, 251, 0.72)`）。
- **横向分段与分类胶囊条（`MuiToggleButtonGroup`）**：多选一筛选条（如工具目录分类、外部账户能力筛选）统一采用单行不折行（`flexWrap: nowrap` + `overflowX: auto` + 隐藏滚动条 + 滚轮横向滚动辅助）的净白选中胶囊槽，**严禁** `flexWrap: wrap` 折成两行或套叠双层描边。
- **原生胶囊开关（`MuiSwitch`）**：采用 `42×24px`（小号 `34×20px`）OS 胶囊内嵌圆滑块造型，禁用外扩圆形 hover 涟漪光晕，保持设置行紧凑干净。
- **独立红绿灯多窗口管理器（`DesktopWindowManager` + `OsAppWindow`）**：支持同时打开、标题栏拖拽移动、点击置顶聚焦、`🔴` 关闭、`🟡` 最小化缩回程序坞、`🟢` 全屏铺满/还原。双栏窗口采用 **左侧高透磨砂侧栏（`--window-sidebar-glass`，顶置红绿灯 + 搜索框 + 分组列表）+ 右侧无黑边浅底主画布（`--window-canvas-glass` + 纯白无描边分组面 `--window-group-surface`）**，严禁添加深灰描边。
- **四大核心窗口应用 + 辅助刷机工具**：
  1. **系统设置（`SystemSettingsWindow`）**：复刻 macOS 系统设置双栏结构，统一收口连接配对、Wi‑Fi 网络、外观模式、桌面与程序坞、AI 模型、消息通道、外部账户、显示、音频、总线与 GPIO/传感器（移除旧版割裂的右侧网页抽屉）。
  2. **设备监视器（`DeviceMonitorWindow`）**：左栏切换设备总览仪表盘与运行记录/自检诊断。
  3. **技能与工具（`ExtensionsWindow`）**：左栏切换内置技能管理与工具目录。
  4. **AI 会话终端（`ChatDialog windowMode`）**：独立双栏实时流式对话窗口。
  - **辅助工具 — 在线烧录（`FirmwareFlashDialog windowMode`）**：不进入程序坞常驻主入口，也不作为仪表盘主按钮；仅收纳于左上角系统菜单辅助分组及「连接设备」底部弱化辅助链接中按需唤起。
- **紧凑系统菜单栏 `TopBar`（34px）与零裁切程序坞 `Taskbar`**：顶栏随当前聚焦窗口动态切换活动应用标题，下拉菜单采用紧凑 `13px` 左对齐纯文本项（不混用 2D 线框图标）；程序坞内外容器均保持 `overflow: visible`，确保左/右/底任一停靠方向悬停放大均无边缘裁切。

## 组件与布局

- **顶栏**：与主体同宽逻辑一致，样式遵循壳层 token；允许轻台座与眉题胶囊，但不能再另起材质体系
- **卡片 / 列表**：优先用主题提供的 Card、Paper 等组件样式，不额外加第二套重影或粗边框
- **按钮 / 输入框**：使用主题已定制的 MUI 组件，保持明确 3D 触感，但 hover / active 位移必须克制

### 列表：静态行 vs 可点击导航

- **静态多行列表**（仅展示、非导航）：`src/theme/listItemStyles.ts` 的 **`SETTINGS_SECTION_LIST_ROW_SX` / `SETTINGS_SECTION_LIST_EMPTY_SX`**（如 Tools / Skills 区块内列表），浅底、圆角与输入 well 一致。
- **可点击侧栏 / 子导航行**：使用 **`ListItemButton`**，**选中 / hover / 无 ripple** 由 **`appTheme` 的 `MuiListItemButton`** 统一，调用方（如 `ConfigSubNavLayout`）**只写布局类 `sx`**（`py` / `px` / `width` / `whiteSpace` 等），**禁止**在页面重复粘贴 `&.Mui-selected` 色块与圆角。
- **窄屏子导航**：横向子导航的 `ListItem` 必须按内容宽度排布，禁止继承默认 `width: 100%` 把每个分区撑成一屏；当前路由与可见高亮必须同步。

### Toast（Snackbar）

- **单一路径**：全局反馈使用 **`ToastProvider` + `useToast`**（基于 MUI **`Snackbar`**）。
- **职责划分**：**结构样式**（圆角、字重、字号、无边框阴影、`1px solid` 边框骨架）在 **`MuiSnackbarContent`** 的 `styleOverrides`；**成功 / 警告 / 错误** 的底/边/字色仅在 **`ToastProvider`** 中按 variant 注入，避免在业务里复制一整段 Snackbar 样式。

### Slider

- **轨道 / 滑块 / 圆角** 等在 **`MuiSlider`** 的 `styleOverrides` 中统一；业务页面 **禁止** 再写一套 `& .MuiSlider-thumb/track/rail` 重复主题。
- **页面内仅保留布局型 `sx`**（例如 **`maxWidth`、`mt`** 等与表单排版相关的约束）。

### 拟物 3D 图标（导航与仪表盘）

- **路径单源**：`src/config/osIcons.ts`（`OS_ICON_NAV`、`OS_ICON_DASHBOARD`、`OS_ICON_SHELL`）；展示统一用 **`Os3dIcon`**（与任务栏 `OsIcon` 同滤镜，父级给足尺寸）。
- **页内尺寸口径**：工具管理页列表图标尺寸与图标槽位使用 `LAYOUT_TOKENS.toolsListIconPx` / `LAYOUT_TOKENS.toolsListIconSlotPx`，不要在页面里重复写死 `24px`、`40px` 一类 magic number。
- **新增或替换资源**：优先扩展当前 **Industrial OS3D** 生成管线（`scripts/generate_industrial_os3d_icons.py` + `scripts/industrial_os3d/icon_groups/*`），保持统一 palette、primitive 与对象优先的构图口径；消费语义和现有文件名不一致时必须新增语义命名资产，不把错名资源重画成另一种含义。若参考第三方资源，也只能作为语义参考，不应直接回贴到 shipped `public/icons/`。更新后用 `--audit-dir` 生成总览板与几何指标，检查主体饱满度、dock 小尺寸识别和是否出现线稿化。

## 反馈分层与语义色

- **语义色单源**：状态表达只使用 `--semantic-success`、`--semantic-warning`、`--semantic-danger`，禁止继续使用评分色表达成功/错误。
- **分层规则**：
  - 配置保存（LLM/通道/系统等带标题行「保存」的区块）仅用页内 `SaveFeedback`，经 `SettingsSection` 的 `belowTitleRow` 放在标题行下方全宽（标题行仍为单行 flex），`SaveFeedback placement="belowTitle"`，禁止重复 Toast。
  - 设备连接/配对前置条件使用 `DeviceBanner` + 侧栏禁用提示；点击禁用导航可用 warning Toast。
  - 全局生命周期事件（如重启完成/超时）与无锚点操作（如技能状态更新失败）使用 Toast。
  - 页面加载失败使用 `InlineAlert` + 重试，不用 Toast 抢焦点；`InlineAlert` 必须把 `Failed to fetch` 这类底层 transport 文案归一化为产品语义，并使用轻奶玻璃状态条表达语义色，禁止左侧粗强调线和浏览器式整条红色错误横幅。
  - 页面主体状态必须互斥：`loading`、阻塞性 `error`、`empty` / `unsupported` / `connect-first`、正式内容四者只能出现一种；只有在“已有旧数据、刷新失败”时，才允许在正式内容上方叠一条 `InlineAlert`。
  - `PanelStateBlock`、`DeviceBanner`、面板内 warning / danger notice 统一使用柔和毛玻璃语义面，不再用左侧竖向强调条。
  - 局部操作失败（如 WiFi 扫描）优先在操作区就地展示错误并提供重试。
- **可访问性**：错误 Toast 使用 `role=\"alert\"` + `aria-live=\"assertive\"`；成功/警告使用 `aria-live=\"polite\"`。

## 主题品牌（ThemeBrand）

- **单源**：`src/config/themeTokens.ts` 的 `ThemeBrand`、`THEME_BRAND_KEYS`、`tokenMap`；默认偏好见 `appPreferencesContext.ts`。
- **`logo`（默认）**：与 `public/logo.png` 对齐，但背景收敛为更干净的控制台中性色。浅色模式主色 `#5f47d4`、强调 `#1398b6`；深色模式主色 `#8c79f3`、强调 `#29c7de`，避免整页泛紫发脏。
- **已移除**：原「爱马仕橙」`orange` 品牌；本地若仍存 `themeBrand: "orange"` 的偏好会被视为无效并回退到默认 `logo`。

## 设计约束清单（写 UI/样式时必须遵守）

以下为 `.cursor/rules/design-constraints.mdc` 的完整内容来源，AI 与开发写样式时以此为准：

- **Token 化**：禁止在组件和 theme 的 styleOverrides 中硬编码色值、圆角、动效时长、焦点环等。颜色用 `var(--primary)`、`var(--border)`、`var(--card)`、`var(--foreground)` 等；**文案层级优先 `var(--text-primary)` / `var(--text-secondary)` / `var(--text-tertiary)` 或 `TEXT_*_SX`**。圆角用 `var(--radius-control)`、`var(--radius-card)`、`var(--radius-chip)`；动效用 `var(--transition-duration)`、`var(--ease-emphasized)`；焦点环用 `var(--focus-ring-width)`、`var(--focus-ring-offset)`。单源为 `src/config/themeTokens.ts`（ThemeTokens + LAYOUT_TOKENS）、`appTheme` 注入的 `:root` 变量，以及 **`panelStyles` / `listItemStyles` 中的版面与列表预设**。
- **风格**：iOS 毛玻璃、清透轻盈；禁止恢复厚重实色卡片、多层拟物阴影或重边框。
- **阴影**：统一使用 `--card-glass-shadow`（3 层轻影）；禁止大面积高模糊脏灰重影；`--os3d-content-plate-stack` 仅用于非玻璃化的遗留场景，新组件不得引入。
- **边框**：分割用 `var(--border)` 或 `var(--border-subtle)` 的细线，不写死色值；卡片描边使用 `var(--card-glass-border)`；表单轮廓用 `var(--form-outline-rest)`。
- **布局**：内容宽度用 `CONTENT_MAX_WIDTH` / `maxWidth="lg"`，不写死 1200 等数字；页级/滚动区用 **`PAGE_STACK_OUTER_SX` / `PAGE_SCROLL_STACK_SX`**，纵向间距用 **`LAYOUT_TOKENS`**。
- **表单与说明**：`SettingsRow` 纵向；**禁止**左右分栏拉空；helper **不要**用窄 `maxWidth` 过早断行。
- **列表与导航**：静态列表行用 **`listItemStyles`**；侧栏/子导航 **`ListItemButton`** 交互样式只在 **`MuiListItemButton`**，页面不写重复 selected/hover。
- **Toast**：只用 **`useToast`**；外观分层遵守上文「Toast（Snackbar）」；业务代码不复制 Snackbar 全套样式。
- **Slider**：样式只在主题 **`MuiSlider`**；页面只保留布局型 `sx`。
- **组件**：优先用主题已定制的 MUI 组件，不额外加第二套重影或粗边框。
- **新增 token**：在 themeTokens 中定义，并在 appTheme 的 `:root` 中注入对应 CSS 变量。

## 变更与扩展

- 新增页面或组件前请对照本文档（含上节约束清单），确保不引入重阴影、重边框与硬编码色值/尺寸/动效。
- 新增颜色或尺寸 token 时：颜色放入 `ThemeTokens`（按 mode/brand），布局/动效放入 `LAYOUT_TOKENS`，并在 `appTheme` 的 `:root` 中注入对应 CSS 变量。
- 状态管理与请求入口评审基线：`docs/STATE_MANAGEMENT.md`（状态分层、统一 API 入口、统一保存反馈）。
