# Obsidian DB 界面重构与功能增强计划

## 1. 目标与范围

把当前的「可用但偏装饰」的本地数据库启动器，升级为一款**克制、专业、信息优先**的桌面数据库工作台，并补齐 4 个高价值功能。

本次范围（用户已确认全选）：

1. **前端界面重构**：去掉拱门/光束/噪点/hero 材质等装饰，改为 Linear / TablePlus 式的深色专业工具风格，建立设计令牌与复用组件层。
2. **新增实用功能**：连接信息增强、全局实例搜索与批量操作、实时日志 + 通知中心、SQL/命令查询台。
3. **修复假数据与不一致**：工作台假折线/假柱状图、`runtimeId` 缺失、`⌘ N` 文案、无效「镜像源」设置、恒真的「本地引擎已连接」。
4. **架构治理**：拆分 Rust `state.rs`（889 行）、抽出前端复用组件、清理死依赖、补关键单测。

**不做**（明确排除，避免范围失控）：浅色主题、MongoDB 命令控制台、跨大版本原地升级、局域网访问、自动更新与代码签名、应用图标重绘（可作为后续独立任务）。

---

## 2. 现状分析（已核实）

| 维度 | 事实 |
| --- | --- |
| 形态 | Tauri 2 + React 19 + TS 5.9 + Vite 7，仅 Windows；无路由库、无状态库、无 CSS 框架 |
| 样式 | 单一 [styles.css](file:///e:/桌面管理/本地数据库一键启动器/src/styles.css) 55KB / 392 行，**三层覆盖 + 末尾追加**，无令牌文件 |
| 前端规模 | 8 个组件，全部逻辑压缩在超长单行 TSX 中，页头/状态胶囊/空态/按钮重复手写 |
| 后端 | [state.rs](file:///e:/桌面管理/本地数据库一键启动器/src-tauri/src/state.rs) 889 行 God Object；四种库靠官方 CLI 子进程启停 |
| 类型缺口 | Rust `DbInstance.runtimeId` 已序列化，但 [types.ts](file:///e:/桌面管理/本地数据库一键启动器/src/types.ts#L18-L32) 未声明，实例页无法展示运行时归属 |
| 假数据 | [Dashboard.tsx](file:///e:/桌面管理/本地数据库一键启动器/src/components/Dashboard.tsx#L15-L17) 内联固定 SVG 折线 + 硬编码 12 根内存柱 |
| 无效功能 | 「镜像源」下拉无任何后端消费（`catalog.rs` 中 `mirrors` 恒为空）；快捷键提示 `⌘ N` 与实现 Ctrl 不符 |
| 状态栏 | [App.tsx](file:///e:/桌面管理/本地数据库一键启动器/src/App.tsx#L49) 恒显示「本地引擎已连接」，刷新失败也不变 |
| 存储统计 | 只有整根目录 `dataRootBytes`，存储卡「{instances.length + 1} 个目录」是猜的 |
| 日志 | 打开弹窗时拉一次，无实时 tail、无来源切换、无搜索 |
| 危险操作 | 删除实例/卸载运行时使用浏览器原生 `confirm`，与整体风格割裂 |
| 死依赖 | `@radix-ui/react-dropdown-menu`、`@radix-ui/react-progress`、`@playwright/test` 全未使用 |
| 文档 | README 宣称「多版本共存」，实际 `catalog.rs` 每类仅 1 个版本 |

### 调研结论（同类产品能力对比）

参考 DBngin、ServBay、Laragon、TablePlus、DBGate 的公开能力，本项目**最值得补、而当前完全缺失**的是：

- 连接信息的**多格式一键复制**（URI / JDBC / CLI / .env）与密码按需查看——这是开发者每天最高频的动作。
- **全局搜索/命令面板**与批量启停——实例多起来后当前工作台无法管理。
- **实时日志与失败通知**——当前崩溃/下载失败只能靠用户自己点进详情发现。
- **内置查询台**——DBngin/ServBay 都内置 phpMyAdmin/Adminer；本项目无任何数据浏览入口。

后续可做（本次不实现，写入 README「路线图」）：内置 Adminer 一键部署、Deep link 打开 TablePlus/DataGrip、真实指标时序采样、多版本目录、定时备份。

---

## 3. 设计决策

### 3.1 视觉方向：克制深色专业工具

- 删除 `backdrop-scene`、`ambient`、`noise`、`hero-material`、`hero-orbit`、`ridge`、`glint` 等装饰 DOM 与样式。
- 扁平面板 + 1px 分隔线 + 极弱阴影；不再用大面积玻璃渐变与光斑。
- 侧栏不再悬浮成卡片，改为贴边面板（右侧 1px 分隔），减少「仪表盘玩具感」。
- 字号回归工具尺度：11/12/13/14/18/24；品牌字不再用 2.2px 字距。
- 动效只保留 120–180ms 的透明度/位移过渡；遵循 `prefers-reduced-motion`。
- 图标继续用 Phosphor（`weight="regular"/"light"`），尺寸统一 16/18/20。

### 3.2 设计令牌（`src/styles/tokens.css`）

```
色板  --bg #0b0c0e / --surface #111315 / --surface-2 #16191c / --surface-3 #1c2024
      --border rgba(255,255,255,.07) / --border-strong rgba(255,255,255,.14)
      --text #e7e9ec / --text-2 #a6adb5 / --text-3 #6f777f
      --accent #4fd1b0 / --accent-fg #062019 / --accent-soft rgba(79,209,176,.12)
      --success #4ade80 / --warning #f0b46a / --danger #f2777a
字体  --font-ui "Segoe UI Variable Text","Microsoft YaHei UI",system-ui,sans-serif
      --font-mono "Cascadia Code","JetBrains Mono",ui-monospace,monospace
尺寸  --space 4 的倍数（4/8/12/16/20/24/32）；--radius-sm 6 / --radius 10
动效  --dur-fast 120ms / --dur 180ms / --ease-out cubic-bezier(.2,.8,.2,1)
```

- 使用 CSS `@layer tokens, base, layout, components, pages, utilities;` 明确层叠顺序，**彻底消除现在的三层覆盖问题**。
- 布局用 Grid/Flex + 容器查询（目录卡片 `grid-template-columns: repeat(auto-fill, minmax(260px,1fr))`），只在 shell 层保留 1100px / 1400px 两个媒体查询。
- 设置 `color-scheme: dark`，原生滚动条/表单控件统一深色。

### 3.3 组件层（新建 `src/components/ui/`）

`Button`（primary/secondary/ghost/danger × sm/md/loading）、`Card`、`StatusPill`、`PageHeader`、`EmptyState`、`Field`（label/hint/error）、`Segmented`、`Modal`（Radix Dialog 封装）、`ConfirmDialog`（Radix AlertDialog，替换原生 confirm）、`Toolbar`、`Metric`、`DataTable`（虚拟滚动，复用 `@tanstack/react-virtual`）、`Toast`。

所有页面只允许用这些原语拼装，禁止再写一次性按钮/胶囊样式。

### 3.4 功能边界

- 查询台 v1：支持 **MySQL / PostgreSQL / Redis**；MongoDB 显示「暂不支持，请复制连接串在 mongosh/Compass 中使用」并禁用执行。
- 实时日志：轮询最后 64KB（1.5s），不做 WebSocket/Channel，避免过度设计。
- 批量操作：前端 `Promise.allSettled` + 后端新增 `stop_all_instances`；单条命令复用现有 IPC。
- 通知中心：**纯前端派生**（实例 `error` + 下载 `failed` + `lastError`），不新增后端通知表。

---

## 4. 后端改动（Rust）

### 4.1 拆分 `state.rs` → `src-tauri/src/state/` 目录

| 新文件 | 内容 |
| --- | --- |
| `state/mod.rs` | `AppState` 结构体、`new()`、`root()`、`operation()`、`set_status()`、`notify()`、缓存字段（存储统计） |
| `state/instances.rs` | `create` / `start` / `stop` / `stop_all`（改为 `pub(crate)` 供新命令调用）/ `delete` / `change_port` / `change_password` |
| `state/dashboard.rs` | `dashboard()`、`logs()`、新增 `log_tail()`、`storage_usage()` |
| `state/settings.rs` | `save_settings()`、数据根切换校验 |
| `state/migration.rs` | `export_backup()` / `import_backup()` / `uninstall_runtime()` |

字段改为 `pub(crate)`，各文件写 `impl AppState`。`main.rs`、`diagnostics.rs` 的 `crate::state::AppState` 引用保持路径不变。删除旧 `state.rs`。**验收：`cargo test` + `cargo clippy -- -D warnings` 全绿后再动功能。**

### 4.2 新增命令（`main.rs` 注册）

| 命令 | 签名 | 说明 |
| --- | --- | --- |
| `log_tail` | `(id, source: "server"\|"launcher") -> LogTail { content, size }` | 读对应日志最后 64KB，复用现有脱敏；文件不存在返回空串 |
| `storage_usage` | `() -> StorageUsage` | 见 4.3，`spawn_blocking` + 30s 缓存 |
| `stop_all_instances` | `() -> Result<()>` | 复用内部 `stop_all()`，供批量操作与托盘 |
| `reveal_password` | `(id) -> String` | 显式读取 keyring 密码；仅前端「查看密码」按钮调用 |
| `run_console` | `async (id, input: String) -> QueryResult` | 见 4.4 |

### 4.3 存储统计 `StorageUsage`（`models.rs` + `state/dashboard.rs`）

```
dataRoot: String, total: u64,
runtimes / instances / downloads / metadata: u64,
instanceBytes: Vec<{ id, bytes }>,
runtimeCount / instanceCount: usize,
diskTotal / diskFree: u64   // 用 sysinfo 磁盘信息，支撑存储环真实百分比
```

递归统计放到 `spawn_blocking`，结果缓存 30 秒，避免工作台每 2 秒事件刷新时反复扫盘。提供 `refresh: bool` 参数或独立命令 `storage_usage(force)` 供用户手动刷新。

### 4.4 查询台 `src-tauri/src/console.rs`（新增）

```rust
pub struct QueryResult { columns: Vec<String>, rows: Vec<Vec<String>>,
  affected: Option<u64>, elapsed_ms: u64, truncated: bool,
  message: Option<String>, kind: String } // "table" | "message"
```

- 前置校验：实例必须 `running`；`input` 非空；仅允许**单条语句**（忽略末尾分号后，若仍有 `;` 则报错）。
- **MySQL**：`mysql --batch --default-character-set=utf8mb4 -h 127.0.0.1 -P {port} -u {user}`，SQL 经 stdin 传入，密码走 `MYSQL_PWD`。TSV 首行为列名，解析 `\t \n \\` 转义。
- **PostgreSQL**：`psql --csv -q -v ON_ERROR_STOP=1 -h 127.0.0.1 -p {port} -U {user} -d postgres`，SQL 经 stdin，密码走 `PGPASSWORD`；用 `csv` crate 解析。新增依赖 `csv = "1"`。
- **Redis**：`redis-cli --no-auth-warning -h 127.0.0.1 -p {port}`，命令经 stdin，密码走 `REDISCLI_AUTH`；结果按纯文本单列返回。
- **MongoDB**：直接返回 `message = "MongoDB 暂不支持命令控制台"` 的错误结果，前端禁用。
- 限制：超时 30s、最多 500 行 / 256KB，超出置 `truncated = true`；错误信息复用 `process::redact`。
- 新增 `process::run_capture(..., timeout)`，`run_checked` 改为调用它（默认 90s），避免复制进程代码。

### 4.5 其他后端修正

- `models.rs`：新增 `LogTail`、`StorageUsage`、`QueryResult`；`DbInstance` 已有 `runtimeId`，无需改。
- `catalog.rs`：删除空的 `mirrors` 字段相关逻辑（保留字段以免前端大改则不必，前端同步删）。
- `downloader.rs`：`download_source` 不再参与（前端移除该设置项）；保留 `AppSettings.download_source` 字段以兼容已存 JSON。
- 单测：`console.rs` 的 TSV/CSV 解析、语句单条校验；`storage` 分目录统计；`log_tail` 截断。

---

## 5. 前端改动（React）

### 5.1 样式架构

```
src/styles/index.css      // @layer 声明 + @import
src/styles/tokens.css
src/styles/base.css       // reset、focus-visible、滚动条、selection
src/styles/layout.css     // shell / sidebar / topbar / statusbar
src/styles/components.css // 按钮、卡片、胶囊、表单、弹窗、表格、toast
src/styles/pages/{dashboard,instances,catalog,downloads,settings,console}.css
```

- 删除 [styles.css](file:///e:/桌面管理/本地数据库一键启动器/src/styles.css)，`App.tsx` 改 `import './styles/index.css'`。
- 不再出现同选择器多处覆盖；页面专属样式只进 `pages/*.css`。

### 5.2 应用外壳 `App.tsx` + `Sidebar.tsx`

- 删除全部装饰层 DOM（第 37 行）。
- 页面扩展：`Page = 'overview' | 'instances' | 'catalog' | 'downloads' | 'settings'`；新增「实例」页。
- 顶栏：面包屑 + 全局搜索入口（Ctrl K）+ 通知中心按钮（真实未读角标）+ 新建实例。
- 状态栏：真实数据——实例数/运行中数/数据根路径/引擎状态（`refresh` 失败显示「连接中断」）。
- 侧栏：导航项 工作台 / 实例（运行数徽标）/ 数据库目录 / 下载任务（进行中数徽标）/ 设置；底部只留一条安全说明与版本号。
- 快捷键：`Ctrl+N` 新建、`Ctrl+K` 命令面板、`Esc` 关闭；快捷键提示改为 `Ctrl N`。

### 5.3 工作台 `Dashboard.tsx`（重写）

| 内容 | 真实数据来源 |
| --- | --- |
| 指标：实例总数 / 运行中 / 内存合计 / 磁盘占用 | `instances.length`、`filter(status==='running')`、`sum(memoryBytes)`、`storage_usage.total` |
| 运行中实例列表（最多 4） | 真实 `instances`，内存条按各实例 `memoryBytes` 归一化 |
| 存储卡 | `storage_usage`：runtimes/instances/downloads 分项 + `diskFree/diskTotal` 画真实百分比环 |
| 最近活动 | 派生错误与下载失败（与通知中心同源） |
| 空状态 | 0 实例时显示引导：① 下载运行时 ② 创建实例 |

删除内联折线 SVG 与硬编码柱状数组。

### 5.4 新页面 `Instances.tsx`

- 工具栏：搜索（名称/端口/类型）、类型 Segmented、状态筛选、排序（名称/端口/内存）、批量操作条。
- 列表用 `DataTable`（行：复选框、类型徽标、名称、版本、端口、状态、运行时长、内存、操作），>50 行启用虚拟滚动。
- 批量：启动 / 停止（调用 `stop_all_instances` 或逐条）/ 删除（`ConfirmDialog`）；结果用一条汇总 toast。
- 顶部「全部启动 / 全部停止」。

### 5.5 实例详情拆分 `src/components/instance/`

`InstanceDetail.tsx`（壳 + Tabs）、`OverviewTab.tsx`、`ConnectionTab.tsx`、`LogsTab.tsx`、`ConsoleTab.tsx`、`SettingsTab.tsx`、`ConnectionCard.tsx`。

- **概览**：状态、PID、内存、运行时长、实例目录（可打开）、存储占用（`storage_usage.instanceBytes`）、启停/删除（AlertDialog）/导出备份。
- **连接**（新）：Segmented 切换 URI / JDBC / CLI / .env，每项一键复制；「查看密码」调用 `reveal_password`，15 秒后自动隐藏；提供 URI 二维码（新增 `qrcode.react`）。格式示例：
  - MySQL `mysql://user:pass@127.0.0.1:3306`；`jdbc:mysql://127.0.0.1:3306/?useSSL=false`；`mysql -h 127.0.0.1 -P 3306 -u root -p`
  - PG `postgresql://...`；`jdbc:postgresql://...`；`psql ...`
  - Mongo `mongodb://user:pass@127.0.0.1:27017/?authSource=admin`；`mongosh ...`
  - Redis `redis://:pass@127.0.0.1:6379/0`；`redis-cli -h 127.0.0.1 -p 6379`
- **日志**：来源 Segmented（server / launcher）、自动刷新开关（1.5s 调 `log_tail`）、关键字过滤（前端）、自动滚底、打开日志目录、导出诊断包。
- **查询台**：见 5.6。
- **设置**：改端口、改密码、打开配置目录、复制配置文件路径。

### 5.6 查询台 `ConsoleTab.tsx`

- 单行/多行 SQL 编辑器（`textarea` + 等宽字体，`Ctrl+Enter` 执行），历史记录存 `localStorage`（最近 20 条，可点选回填）。
- 运行中才可执行；Redis 显示为「命令」模式；MongoDB 展示禁用提示。
- 结果区：`DataTable` 虚拟滚动（列名 + 单元格），状态行显示行数/耗时/是否截断；错误用等宽错误块展示。
- 不注入 LIMIT，仅后端截断并提示。

### 5.7 通知中心 `NotificationCenter.tsx`

- Popover（新增 `@radix-ui/react-popover`）列出：实例异常（`status==='error'` 或 `lastError`）、下载失败、暂停任务。
- 每项操作：查看日志（打开对应实例 Logs）、重试下载、忽略（`localStorage` 记录 dismissed）。
- 铃铛角标 = 未忽略条目数；空态显示「暂无需要处理的事项」。

### 5.8 命令面板 `CommandPalette.tsx`

- Radix Dialog 实现，`Ctrl+K` 打开；输入框 + 分组列表：实例（跳详情）、页面（5 个）、操作（新建实例 / 全部启动 / 全部停止 / 打开数据目录 / 导入备份）。
- 键盘 ↑↓ 选择、Enter 执行、Esc 关闭；`role="combobox"/"listbox"` + `aria-activedescendant`。

### 5.9 目录 / 下载 / 设置页

- **目录**：容器查询自适应网格；类型筛选用 `Segmented`；卸载运行时改用 `ConfirmDialog`；卡片信息密度提高（版本、渠道、大小、已安装状态、操作）。
- **下载**：进度条用统一样式；增加「重试」（失败/取消可点）、「清除已完成」（前端隐藏）；显示速度；空态保留。
- **设置**：删除「默认下载渠道」下拉（无效功能），替换为一行只读说明「仅使用官方源 + SHA-256 校验」；保留数据根、导入备份、三个开关；说明文案与实现对齐。

### 5.10 类型与数据层

- [types.ts](file:///e:/桌面管理/本地数据库一键启动器/src/types.ts)：`DbInstance` 补 `runtimeId: string`；新增 `LogTail`、`StorageUsage`、`QueryResult`、`ConsoleFormat`；`Page` 增加 `instances`。
- [api.ts](file:///e:/桌面管理/本地数据库一键启动器/src/lib/api.ts)：新增 `logTail`、`storageUsage`、`stopAll`、`revealPassword`、`runConsole`。
- [demo.ts](file:///e:/桌面管理/本地数据库一键启动器/src/lib/demo.ts)：补齐新字段与新方法，**仅用于 `vite dev` 的浏览器预览**，不参与产品功能，不做测试断言依据。
- 新增 `src/lib/format.ts`：字节/时长/时间格式化、剪贴板封装（统一 toast 反馈）。
- 删除死依赖 `@radix-ui/react-dropdown-menu`、`@radix-ui/react-progress`、`@playwright/test`；新增 `@radix-ui/react-popover`、`@radix-ui/react-alert-dialog`、`@radix-ui/react-tooltip`、`qrcode.react`。

### 5.11 假数据 / 不一致修复清单

- [x] 工作台固定折线与硬编码柱状数组 → 删除，换真实指标。
- [x] `⌘ N` → `Ctrl N`。
- [x] 状态栏恒真文案 → 跟随刷新状态。
- [x] 存储卡「实例数 + 1」→ `storage_usage` 真实计数。
- [x] 目录页「多版本共存」文案 → 改为「每类当前提供 1 个维护版本」（与 `catalog.rs` 一致）。
- [x] 设置页无效镜像下拉 → 移除，文案与实现一致。
- [x] `runtimeId` 前端类型缺失 → 补齐并在详情展示运行时 ID。

---

## 6. 实施顺序与阶段验收

| 阶段 | 内容 | 验收 |
| --- | --- | --- |
| P0 | 建立分支基线；`npm ci`、`cargo test`、`cargo clippy` 跑通 | 全绿 |
| P1 | 后端拆分 `state/` + 新增 `log_tail` / `storage_usage` / `stop_all_instances` / `reveal_password` 骨架 | `cargo test` + `clippy -D warnings` |
| P2 | 设计令牌 + `ui/` 原语 + 外壳（App/Sidebar/Topbar/Statusbar）+ 删除装饰层 | `npm run build` 通过；浏览器预览布局正确 |
| P3 | 重写 Dashboard / Instances / Catalog / Downloads / Settings（真实数据） | 空态/有数据态均正确；无假数据残留 |
| P4 | 实例详情拆分 + 连接信息增强 + 实时日志 + 通知中心 + 命令面板 | 真机 `tauri dev` 验证复制/查看密码/日志滚动 |
| P5 | `console.rs` + 查询台（MySQL/PG/Redis） | 单测通过；真机对真实实例执行 SELECT 成功 |
| P6 | 文档更新、依赖清理、README/截图、分阶段提交 | `npm run build` + `cargo test` + 手动冒烟 |

每个阶段结束执行一次 `git commit`（约定式中文提交信息），遵循「改动后提交」规则。

---

## 7. 假设与决策

1. **保留 Radix + Phosphor + Motion**，不引入 Tailwind/shadcn：桌面端组件数量少，手写 CSS 层 + 令牌更可控，避免为一次性页面引入构建复杂度。
2. **查询台用官方 CLI 而非数据库驱动**：与现有健康检查/密码策略一致，零新增重型依赖；代价是输出需解析、Mongo 暂不支持。
3. **密码可显式查看**：本地单用户桌面应用，显式点击 + 15 秒隐藏 + 不写日志，风险可接受；不默认展示。
4. **通知中心纯前端派生**：现有 dashboard 数据已包含错误信息，不新增持久化表。
5. **存储统计缓存 30s**：避免大数据目录阻塞 UI；用户可在存储卡手动刷新。
6. **demo 模式仅 dev**：浏览器预览保留（用于布局验证），但产品功能与验收均以真实 Tauri 实例为准，不使用演示数据交付。
7. **不实现浅色主题与应用图标重绘**：用户已选择单一专业深色方向；图标留作独立任务。
8. 文档必须随代码更新：README 的功能表、界面截图、当前边界、路线图同步修改，避免再次出现「多版本共存」类不一致。

---

## 8. 验证步骤

1. `npm ci`（项目内依赖）→ `npm run build`（`tsc -b` 严格模式 + Vite）。
2. `src-tauri` 下 `cargo test`、`cargo clippy --all-targets -- -D warnings`（使用项目内 `CARGO_TARGET_DIR`）。
3. `npm run test`（vitest）：更新 demo 一致性测试，新增 `format.ts` 纯函数测试；Rust 侧新增解析/统计单测。
4. 真机功能冒烟（`npm run tauri dev`）：
   - 创建并启动一个真实 MySQL 实例 → 工作台指标/内存条/存储统计为真实值；
   - 连接页复制 URI/JDBC/CLI/.env；查看密码并自动隐藏；
   - 日志页自动刷新、切换来源、过滤关键字；
   - 查询台执行 `SELECT VERSION();` 与一条错误 SQL，校验结果与错误展示；
   - 批量启动/停止 2 个实例；命令面板跳转；通知中心出现异常项；
   - 停止/删除实例（AlertDialog）全流程。
5. 浏览器目测（`npm run dev`）只用于检查布局/响应式/空态，不据此判定功能完成。
6. 打包冒烟：`npm run tauri build` 成功生成 NSIS 安装包（不发布）。

---

## 9. 风险与回滚

| 风险 | 缓解 |
| --- | --- |
| `state.rs` 拆分引入回归 | 拆分与功能改动**分两个提交**；拆分后立即 `cargo test`/`clippy`，不做逻辑变更 |
| psql CSV / mysql TSV 解析边界 | 解析函数纯函数化并写单测（含转义、空结果、错误输出） |
| 目录扫描卡顿 | `spawn_blocking` + 30s 缓存 + 手动刷新 |
| 密码明文暴露 | 仅显式操作返回；不落入日志与 toast；前端 15s 自动隐藏 |
| 大规模 CSS 重写造成视觉回退 | 按页面逐步替换；旧 `styles.css` 保留在 Git 历史，可随时对照 |
| 依赖安装体积 | 全部安装到项目 `node_modules`，不使用全局安装 |

---

## 10. 交付物清单

- 新增：`src/styles/**`、`src/components/ui/**`、`src/components/instance/**`、`Instances.tsx`、`CommandPalette.tsx`、`NotificationCenter.tsx`、`src/lib/format.ts`、`src-tauri/src/console.rs`、`src-tauri/src/state/**`。
- 修改：`App.tsx`、`Sidebar.tsx`、`Dashboard.tsx`、`Catalog.tsx`、`Downloads.tsx`、`Settings.tsx`、`types.ts`、`lib/api.ts`、`lib/demo.ts`、`src-tauri/src/{main.rs,models.rs,process.rs,Cargo.toml}`、`package.json`、`README.md`。
- 删除：`src/styles.css`（内容迁移）、`src-tauri/src/state.rs`（拆分）、三个死依赖。
- 文档：README 功能表/截图/边界/路线图与实现一致。

---

## 11. 追加：Motion Prompt 动效更新（用户后续要求）

在原有重构基础上，接入 [Motion Prompt](https://showheyohtaki.github.io/motion-prompt/)（MIT）中适合桌面工具的 11 个效果，并收敛幅度：

| 编号 | 效果 | 落地位置 |
| --- | --- | --- |
| #007 | Count-up | 工作台实例数、运行数、内存、数据目录占用 |
| #022 | Light sweep | 主按钮悬停扫光 |
| #056 | Toast | 右下角滑入 + 倒计时条 |
| #057 | Tabs | 实例详情页签滑动下划线 |
| #060 | Segmented | 类型/状态筛选滑动高亮块 |
| #069 | Skeleton | 存储统计骨架屏 |
| #071 | Badge | 通知中心角标弹入计数 |
| #079 | Scroll progress | 主内容区顶部 2px 进度线 |
| #081 | Hover lift | 指标卡、实例卡、版本卡上浮与阴影 |
| #084 | Magnetic button | 顶栏「新建实例」轻微磁吸 |
| #092 | Page transition | 页面内容横向擦除转场 |

实现约束：统一通过 `MotionConfig` 的 `reducedMotion` 跟随系统偏好与「减少视觉特效」开关；不新增动效依赖（沿用 `motion`）。

---

## 12. 最终视觉方向：液态玻璃（覆盖 3.1 的深色方案）

用户后续提供了 Apple HIG Materials 风格的液态玻璃规范，视觉方向从「克制深色」调整为「暖纸色 + 悬浮玻璃 + 实色阅读卡」，第 3.1 节中关于深色玻璃的方案以本节为准。

- **色彩**：纸张 `#F3F2ED`、墨色 `#202929`、深海场景 `#25414A`、薄雾 `#E4EFEB`、焦点鼠尾草 `#557B79`。
- **层级**：场景层（深海面板 + 细网格 + 柔光）→ 悬浮玻璃侧栏 / 搜索 / 临时浮层 → 实色阅读卡（`#FCFCFA`，24px 圆角，24px 内边距）。
- **真实折射**：`src/components/ui/GlassSurface.tsx` + `src/lib/glass.ts` 生成 SDF 圆角位移图，通过 `feImage` + `feDisplacementMap` 在 `backdrop-filter` 中产生边缘弯折；中心平坦，边缘带宽可配；不支持的浏览器退化为磨砂 + 一像素高光。
- **交互**：玻璃控件按下 110ms 压缩到 `scale(.96)`，释放 420ms 回弹；侧栏选中片与分段控件使用 `layoutId` 滑动；遵循 `prefers-reduced-transparency` 与 `prefers-reduced-motion`。
- **落地位置**：侧栏（clear）、顶部搜索（tint）、通知按钮 / 通知弹层、命令面板、弹窗、AlertDialog、Toast 均使用 `GlassSurface`；表格、指标卡、版本卡、设置分区保持实色。

验证结果：`npm run build` 通过；浏览器实测侧栏玻璃 `backdrop-filter` 含 `url(...)`、DOM 中存在 `feDisplacementMap`，场景面板与侧栏矩形逐像素对齐，控制台无错误。

---

## 13. 追加：自制定安装器与卸载流程

- `installer/` 是独立 Tauri 应用，嵌入主程序与 199KB 的 `Uninstall.exe`，提供液态玻璃安装界面、目录选择、进度与完成页。
- 安装写入 `obsidian-db.exe`、`Uninstall.exe`、`install.json`，创建桌面/开始菜单快捷方式，并注册 `HKCU` 卸载项。
- 主程序新增 `--uninstall` 模式与「设置 → 卸载应用」入口；卸载面板支持**保留数据库数据**或**确认后连同数据目录删除**。
- 清理由独立 PowerShell 进程在应用退出后执行：删除快捷方式、注册表、安装目录；数据目录仅在存在 `metadata/launcher.db` 或 `instances` 标记时删除，避免误删任意目录。
- `Uninstall.exe` 只是入口：它启动 `obsidian-db.exe --uninstall`；若主程序已在运行，单实例回调会把现有窗口切换到卸载界面并缩放到 820×640。
- 已验证：自定义目录安装、保留数据卸载、删除数据卸载、运行中 `Uninstall.exe` 切换界面；保留/删除两种路径均正确清理安装目录与注册表。
- 发布：`installer/build.ps1` 产出 `release/Obsidian-DB-Setup-0.1.0.exe` + SHA-256。
