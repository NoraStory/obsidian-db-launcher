<div align="center">

# Obsidian DB

**Windows 本地数据库工作台**

在 Windows 上运行 MySQL、PostgreSQL、MongoDB 和 Redis。<br>
不依赖 Docker Desktop，也不需要 WSL。

[![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-0f766e?style=flat-square&logo=windows&logoColor=white)](https://www.microsoft.com/windows)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-24c8db?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
[![License: MIT](https://img.shields.io/badge/License-MIT-a3a3a3?style=flat-square)](LICENSE)

[功能](#功能) · [使用](#使用) · [本地开发](#本地开发) · [Releases](../../releases)

<br>

<p>液态玻璃界面 · 实例批量管理 · 连接信息 · 实时日志 · SQL 查询台</p>

</div>

## 关于这个项目

Obsidian DB 把数据库运行时、实例数据、日志和下载缓存放在同一个数据根目录中。数据库由启动器直接管理，不注册 Windows 系统服务；关闭窗口后，实例可以继续运行。

它适合本地开发、接口调试和学习数据库。每个实例有独立的目录、端口和凭据，删除实例不会碰其他项目的数据。

## 功能

| 模块 | 已实现 |
| --- | --- |
| 数据库 | MySQL、MariaDB、PostgreSQL、MongoDB、Redis，以及向量库 Milvus Lite、搜索引擎 Meilisearch、时序库 InfluxDB 3 Core |
| 运行时 | 按需下载、断点续传、SHA-256 校验（每类当前提供一个维护版本）；Milvus Lite 使用内置便携 Python 运行时，解压即用 |
| 实例 | 创建、启动、停止、修改端口、修改密码、删除；搜索、筛选、批量启停与批量删除 |
| 连接 | URI / JDBC / CLI / 环境变量一键复制；按需查看密码、连接二维码 |
| 观测 | 实时日志（来源切换、关键字过滤、自动刷新）、通知中心、诊断包导出 |
| 查询台 | MySQL / MariaDB / PostgreSQL SQL 执行、Redis 命令执行、结果表格与历史记录；Milvus Lite、Meilisearch、InfluxDB 3 请使用官方客户端 |
| 备份迁移 | 停止后导出、逐文件 SHA-256 校验、恢复为新实例 |
| 运行状态 | 健康检查、进程恢复、系统托盘、真实内存与磁盘统计 |
| 界面 | 液态玻璃界面（SVG 边缘折射）、命令面板（Ctrl K）、减少动态效果与减少透明度适配 |

### 下载与运行

- 支持暂停、恢复和取消下载；中断后通过 HTTP Range 继续传输。
- 下载包先校验再发布，损坏文件会隔离为 `.invalid-*`，不会进入正式运行时目录。
- 重启启动器后，通过 PID 和可执行文件路径识别仍在运行的实例。
- Redis 直接运行 `redis-server.exe`，不是 WSL 套壳。

### 本地优先

- 数据库默认只监听 `127.0.0.1`，不开放局域网访问。
- 密码存入 Windows 凭据保管库，不写入启动器的 SQLite 数据库，也不放进启动参数和日志。
- PostgreSQL 使用 SCRAM-SHA-256；MongoDB 创建管理员后启用认证。
- 使用 Windows Job Object 约束进程树，避免退出启动器后留下孤立进程。
- 备份不包含明文密码、日志和诊断信息；恢复时重新写入本机 Windows 凭据保管库。

## 界面

界面采用 Apple HIG 材质思路的液态玻璃：暖纸色画布、悬浮玻璃侧栏、玻璃搜索和临时浮层；正文、表格与复杂信息保留在稳定的实色阅读卡上。在 Chromium / WebView2 中，玻璃表面通过 SVG `feDisplacementMap` 对背景做真实的边缘弯折，而不是只输出模糊；不支持实时折射的环境会退化为磨砂表面 + 一像素定向高光。玻璃控件按下约 110ms 轻压、释放约 420ms 回弹，并遵循「减少动态效果」与「减少透明度」。

- **工作台**：真实的实例数、运行数、内存与数据目录占用；运行中实例列表与存储构成。
- **数据库实例**：按名称、端口或版本搜索，按类型与状态筛选，支持批量启动、停止和删除。
- **实例详情**：概览、连接、日志、查询台、设置五个页签。连接页可复制 URI / JDBC / CLI / 环境变量，并按需查看密码与二维码。
- **通知中心与命令面板**：`Ctrl K` 搜索实例、页面与操作；实例异常和下载失败集中提醒。
- **动效**：参考 [Motion Prompt](https://showheyohtaki.github.io/motion-prompt/)（MIT）的 #007 数字滚动、#022 扫光、#056 Toast、#057 Tabs、#060 分段控件、#069 骨架屏、#071 角标、#079 滚动进度、#081 悬浮抬升、#084 磁吸按钮、#092 页面转场，并针对桌面工具收敛了幅度。
- **材质参考**：[Apple Human Interface Guidelines · Materials](https://developer.apple.com/design/human-interface-guidelines/materials)。

## 安装

从 [Releases](../../releases) 下载 `Obsidian-DB-Setup-0.1.0.exe`，双击运行。安装器使用与主程序一致的液态玻璃界面，可以选择安装目录和是否创建桌面快捷方式。

- 默认安装目录：`%LOCALAPPDATA%\Programs\Obsidian DB`
- 默认数据目录：安装目录下的 `data` 文件夹，不占用 C 盘；从旧版本升级且旧数据目录中已有实例或运行时时，会继续使用原数据目录
- 安装内容：`obsidian-db.exe`、`Uninstall.exe`、`install.json`
- 创建开始菜单快捷方式，并在 `HKCU` 写入卸载项

卸载有三个入口：Windows「设置 → 应用 → Obsidian DB」、安装目录中的 `Uninstall.exe`、应用内「设置 → 卸载应用」。卸载时可以选择保留数据库数据（数据位于安装目录内时会保留 `data` 文件夹），或勾选确认后连同数据目录一起删除。

安装包未做代码签名，首次运行可能出现 Windows SmartScreen 提示；请核对 Release 页面提供的 SHA-256。

## 使用

### 环境要求

- Windows 10 2004 或更高版本 / Windows 11，x64
- Microsoft Edge WebView2 运行时
- 足够的磁盘空间，用于存放数据库安装包和实例数据

### 创建第一个实例

1. 打开「设置」，选择数据根目录。默认位置为 `%LOCALAPPDATA%\ObsidianDB\Data`。
2. 在「数据库目录」中下载需要的运行时。
3. 点击「新建实例」，选择数据库版本，设置名称、端口和密码。
4. 启动实例后，在「连接」页复制 URI、JDBC、CLI 或环境变量到客户端使用。

已有实例后不能直接切换数据根目录，以免旧实例路径失效。关闭主窗口默认进入系统托盘；需要停止全部实例时，请从托盘菜单退出。

## 备份与迁移

1. 在源电脑正常停止实例，打开实例详情，点击「导出备份」。
2. 将 `.zip` 备份包复制到新电脑，并安装备份所需的相同版本运行时。
3. 打开「设置 → 备份与迁移 → 导入备份」，设置新实例名称、端口和原管理员密码。
4. 恢复完成后启动实例，检查数据和客户端连接。

导出只读取停止状态的实例。恢复过程使用临时目录，所有数据文件通过 SHA-256 校验后才创建实例；失败时会清理未完成的数据，不覆盖已有实例。备份只包含数据库数据与实例信息，不包含密码、日志、缓存或数据库运行时。

当前采用同版本数据目录迁移，不执行跨大版本升级。迁移到不同大版本时，仍需使用数据库官方的逻辑导出与导入工具。

## 数据目录

```text
DBLauncherData/
├─ runtimes/                  # 可复用的数据库运行时
│  └─ <database>-<version>/
├─ instances/                 # 相互隔离的数据库实例
│  └─ <instance-id>/
│     ├─ data/
│     ├─ config/
│     ├─ logs/
│     └─ tmp/
├─ downloads/                 # 安装包缓存与续传文件
└─ metadata/
   └─ launcher.db             # 实例元数据，不保存明文密码
```

WebView2、Windows 凭据保管库和 NSIS 安装器仍会使用系统目录；本项目不承诺绝对零系统写入。

## 本地开发

需要 Node.js 22+、Rust 1.85+ 和 Microsoft WebView2。依赖安装在项目目录内，Cargo 缓存也放在本地。

```powershell
npm ci --cache .cache/npm
npm run dev

$env:CARGO_HOME="$PWD/.cache/cargo"
$env:CARGO_TARGET_DIR="$PWD/src-tauri/target"
npm run tauri dev
```

单独构建前端或 Windows 安装包：

```powershell
npm run build

$env:CARGO_HOME="$PWD/.cache/cargo"
$env:CARGO_TARGET_DIR="$PWD/src-tauri/target"
npm run tauri build
```

NSIS 安装包输出到 `src-tauri/target/release/bundle/nsis/`。

### 自制定安装器

`installer/` 是一个独立的 Tauri 安装器，会嵌入主程序与独立卸载入口，支持选择安装目录、创建快捷方式，并注册 `Uninstall.exe`。构建：

```powershell
.\installer\build.ps1
```

产物位于 `release/Obsidian-DB-Setup-0.1.0.exe`，同时生成 `.sha256` 校验文件。安装器的独立构建流程为：主程序 release → `installer/uninstaller` 卸载入口 → 安装器前端 → 安装器可执行文件。

## 检查与测试

```powershell
npm test
npm run build

$env:CARGO_HOME="$PWD/.cache/cargo"
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```

真实数据库测试位于 `src-tauri/src/state/` 的 `e2e_tests` 模块，默认忽略。运行这些测试前，需要准备已下载的运行时，并设置 `OBSIDIAN_E2E_ROOT`、`OBSIDIAN_E2E_PASSWORD`、`OBSIDIAN_E2E_NEW_PASSWORD`。请只使用专用测试目录。

## 当前边界

当前查询台支持 MySQL、MariaDB、PostgreSQL 与 Redis；Milvus Lite、Meilisearch、InfluxDB 3 暂不支持内置查询台，MongoDB 同样请复制连接串在 mongosh 或 Compass 中使用。InfluxDB 3 Core 以 `--without-auth` 本地模式运行（仅监听 127.0.0.1）。跨大版本原地升级、局域网访问、代码签名与自动更新仍不在范围内。备份恢复要求使用相同版本的数据库运行时。自制定安装器与主程序均未签名，公开分发前应配置代码签名以避免 SmartScreen 提示。

## 技术栈

Tauri 2 · Rust · React 19 · TypeScript · SQLite · Motion · SVG 折射

## 许可证

基于 [MIT License](LICENSE) 开源。数据库运行时归各自发布方所有，并适用各自的许可条款。Redis 的 Windows x64 MSYS2 包为社区移植版本，其余数据库使用官方 Windows 发布包。
