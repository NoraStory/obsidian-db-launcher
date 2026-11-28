# Obsidian DB · 本地数据库工作台

Windows 优先的便携数据库启动器。数据库运行时、数据目录、日志和缓存集中存放在用户选择的数据根目录，不注册数据库系统服务，也不依赖 Docker Desktop 或 WSL。

## 已实现

- Tauri 2 + Rust + React + TypeScript，本地资源、最小化 CSP、单实例和系统托盘。
- MySQL 8.4.0、PostgreSQL 17.2、MongoDB 8.0.4 官方便携包，以及 Redis 7.4.11 Windows x64 MSYS2 社区移植包清单，包含文件大小和 SHA-256。
- 下载进度、暂停/恢复、Range 续传、取消、SHA-256 校验、安全 ZIP 解包、暂存发布和损坏文件隔离。
- 实例创建、独立端口、初始化、启停、健康检查、修改密码、修改端口失败回滚和删除。
- 启动器重启后通过 PID 与可执行文件路径恢复进程身份；日志滚动、末尾读取与脱敏诊断 ZIP 导出。
- 无实例引用时可卸载共享运行时；关闭窗口默认进入托盘，退出前列出仍在运行的实例。
- MySQL 初始化后设置 root 密码；PostgreSQL 使用 SCRAM-SHA-256；MongoDB 创建管理员后启用认证。
- Redis 7.4.11 直接运行 Windows 原生 `redis-server.exe`，由启动器管理进程，不注册系统服务，不依赖 WSL。
- 密码存入 Windows 凭据保管库，不写入 SQLite，不出现在启动参数和启动器日志中。
- 实例操作互斥、固定端口、Windows 排除端口检测、IPv4/IPv6 占用检查、Job Object 进程树约束。
- 黑曜控制台界面、键盘可操作弹层、响应式布局和减少动态效果模式。

## 开发

要求：Windows 10 2004+/Windows 11 x64、Rust 1.85+、Node.js 22+、Microsoft WebView2。所有数据库均使用 Windows 原生运行时。

```powershell
npm install --cache .cache/npm
npm run dev
npm run build
$env:CARGO_HOME="$PWD/.cache/cargo"
$env:CARGO_TARGET_DIR="$PWD/src-tauri/target"
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri dev
npm run tauri build
```

默认数据目录为 `%LOCALAPPDATA%\ObsidianDB\Data`。首次使用前在“设置”中选择目标磁盘；已有实例后不能直接切换根目录，以免形成悬空路径。


## 验证

```powershell
npm test
npm run build
$env:CARGO_HOME="$PWD/.cache/cargo"
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml -- -D warnings
```

真实数据库测试位于 `src-tauri/src/state.rs`，默认忽略。它们需要已下载的官方运行时和 `OBSIDIAN_E2E_ROOT`、`OBSIDIAN_E2E_PASSWORD`、`OBSIDIAN_E2E_NEW_PASSWORD` 环境变量，只能使用专用测试根目录。当前已实测 MySQL 8.4.0、PostgreSQL 17.2、MongoDB 8.0.4 的初始化、认证、改密、旧密码失效、端口切换及 MySQL 双实例冲突回滚。

Windows 原生数据库的“自动选择”目前使用已核验发布源，并不伪装执行镜像测速；当前未启用第三方镜像。暂停下载会保留 `.part`，恢复时发送 Range 请求；缓存或下载文件校验失败会隔离为独立 `.invalid-*` 文件，不发布到正式运行时。
## 目录

```text
DBLauncherData/
  runtimes/<database>-<version>/
  instances/<instance-id>/{data,config,logs,tmp}/
  downloads/
  metadata/launcher.db
```

## 安全与边界

- 仅绑定 `127.0.0.1`；不会开放局域网访问。
- 官方 ZIP 的 SHA-256 是固定版本清单的可信基准。未核验镜像不会被偷偷启用。
- Redis 使用固定 SHA-256 校验的 Windows 社区移植包；其他数据库使用官方发布包。
- WebView2、NSIS、Windows 凭据保管库仍会使用系统目录，不承诺绝对零系统写入。
- 数据库自身可能在自己的配置或数据文件中保存认证信息；启动器不在 SQLite 或日志中保存明文密码。
- 首版不提供 SQL 查询台、跨大版本原地升级、备份迁移和局域网暴露。

## 发布

`npm run tauri build` 生成 NSIS 安装包。公开分发前必须配置代码签名、签名更新服务器与签名版本清单；当前仓库不包含私有签名密钥，也不伪造自动更新配置。

## 开源许可证

本项目基于 [MIT License](LICENSE) 开源。数据库运行时归各自发布方所有，并适用其各自的许可条款；Redis 的 Windows x64 MSYS2 包属于社区移植版本。
