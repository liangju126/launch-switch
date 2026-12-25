# LaunchSwitch (`launch-switch`)

[简体中文](#简体中文) | [English](#english)

A native macOS startup items (`LaunchAgents` & `LaunchDaemons`) manager built with **Rust** and [`longbridge/gpui-kit`](https://github.com/longbridge/gpui-kit) (`v1.0.0`).

---

## 简体中文

**LaunchSwitch** 是一个原生 macOS 启动项管理工具，使用 Rust 与 GPUI（`gpui-kit`）构建。它可以扫描并展示系统中的 `LaunchAgents` 与 `LaunchDaemons`，通过彩色拨动开关直观地启用或禁用启动项。

![LaunchSwitch 界面截图](./截图.png)

### 核心功能

- **多目录启动项扫描**：自动读取以下三个常用启动项目录：
  - `~/Library/LaunchAgents`（**用户代理 / User Agent**）
  - `/Library/LaunchAgents`（**全局代理 / Global Agent**）
  - `/Library/LaunchDaemons`（**系统守护进程 / Global Daemon**）
- **所属 App 名称与图标识别**：自动顺着可执行文件路径定位 `.app` Bundle，读取 `Info.plist` 中的应用显示名称并提取展示 App 图标。
- **实时运行状态（PID / 退出码）**：结合 `launchctl list` 与进程表展示 `运行中 · PID`、`未运行` 及非零 `异常退出 (Exit Code)` 状态。
- **Finder 定位与 `.plist` 配置预览**：支持一键在 Finder 中显示 `.plist` 或目标程序，并在右侧详情抽屉中预览完整 XML 配置与复制 Label。
- **精确状态识别**：使用 `plist` 解析 XML 与二进制 `.plist` 配置文件（提取 `Label`、`Program` / `ProgramArguments`、`RunAtLoad`、`Disabled`），并结合 `launchctl print-disabled` 获取实际禁用状态。
- **彩色开关与权限分级**：
  - 不同分类使用不同颜色的开关（用户代理：绿色，全局代理：蓝色，系统守护进程：洋红色）。
  - **用户代理**直接修改当前用户配置并立即生效，无需密码。
  - **全局代理**与**系统守护进程**自动唤起 macOS 原生管理员授权弹窗（Touch ID / 密码）完成修改与启停。
  - 后台异步执行切换操作，等待系统授权时界面不卡顿，取消授权或失败时顶部展示可关闭的提示条。
- **实时搜索与分类筛选**：支持按名称、执行命令或 `.plist` 路径搜索，并可按分类（含“疑似残留”）一键过滤。
- **卸载残留自动检测与清理**：自动检测 `.plist` 指向的可执行文件是否已缺失，标注 `目标缺失 · 疑似残留` 提示，并提供带二次确认弹窗的“清理”按钮（用户级配置移入废纸篓，系统级配置需管理员授权删除）。
- **设置面板（中英双语 & 主题）**：内置右侧滑出设置抽屉，支持实时切换 **简体中文 / English**、**浅色 / 深色主题**，并附带启动项分类说明与版本信息（`v1.0.0`）。

### 启动项分类与权限说明

| 分类 | 目录 | 生效时机 | 开关所需权限 |
| :--- | :--- | :--- | :--- |
| 用户代理 (`User Agent`) | `~/Library/LaunchAgents` | 仅当前用户登录时启动 | 当前用户权限（无需密码） |
| 全局代理 (`Global Agent`) | `/Library/LaunchAgents` | 所有用户登录时启动 | 需要管理员授权 |
| 系统守护进程 (`Global Daemon`) | `/Library/LaunchDaemons` | 系统开机即后台运行，不依赖登录 | 需要管理员授权 |

### 环境要求

- **操作系统**：macOS
- **Rust 工具链**：Rust 1.91+（推荐使用最新稳定版，如 Rust 1.100+）

### 快速开始

```bash
git clone https://github.com/liangju126/launch-switch.git
cd launch-switch
cargo run
```

运行单元测试：

```bash
cargo test
```

### 说明与限制

- 为避免误改受 macOS SIP（系统完整性保护）保护的原生系统服务，默认不扫描 `/System/Library/LaunchAgents` 与 `/System/Library/LaunchDaemons`。
- 部分企业安全软件或自带 WatchDog（看门狗）监控的守护进程，即使关闭后仍可能被自身机制重新拉起。

### 开源协议

本项目基于 [MIT License](LICENSE) 开源。

---

## English

**LaunchSwitch** is a native macOS startup items manager built with **Rust** and [`longbridge/gpui-kit`](https://github.com/longbridge/gpui-kit). It discovers `LaunchAgents` and `LaunchDaemons` on your Mac and provides colorful toggle switches to inspect, enable, or disable them.

![LaunchSwitch Screenshot](./截图.png)

### Features

- **Startup Item Discovery**: Scans standard user and system-wide directories:
  - `~/Library/LaunchAgents` (**User Agent**)
  - `/Library/LaunchAgents` (**Global Agent**)
  - `/Library/LaunchDaemons` (**Global Daemon**)
- **App Name & Icon Resolution**: Resolves enclosing `.app` bundles from executables to display user-friendly app names and icons alongside launchd labels.
- **Live Runtime Status**: Combines `launchctl list` and the process table to display `Running · PID`, `Stopped`, and non-zero `Exited` codes.
- **Finder Reveal & `.plist` Inspector**: Reveal `.plist` files or executables in Finder, inspect formatted `.plist` XML content in a slide-over sheet, and copy labels.
- **Accurate Status Detection**: Parses both XML and binary `.plist` files (`Label`, `Program` / `ProgramArguments`, `RunAtLoad`, `Disabled`) and checks `launchctl print-disabled` overrides.
- **Colorful Toggles & Privilege Handling**:
  - Color-coded `Switch` controls per scope (green for User Agents, blue for Global Agents, magenta for Global Daemons).
  - **User Agents** toggle directly under the current user without a password prompt.
  - **Global Agents** and **Global Daemons** prompt for native macOS administrator authorization (Touch ID / password) to update `.plist` files and `launchctl` domains.
  - Runs toggle operations asynchronously in the background so the UI stays responsive, with dismissible error/cancellation alerts.
- **Live Search & Scope Filtering**: Filter items by label, executable command, or `.plist` path, and filter by scope (including **Leftovers**).
- **Leftover Detection & Cleanup**: Automatically checks whether the target executable in a `.plist` is missing, tags it as `Target Missing · Leftover`, and provides a **Clean** button with a confirmation dialog (moves user `.plist` files to Trash, or prompts for admin authorization to remove system `.plist` files).
- **Settings Drawer**: Slide-over settings sheet with instant **简体中文 / English** language switching, **Light / Dark** theme toggling, a scope legend, and version display (`v1.0.0`).

### Scopes & Permissions

| Scope | Directory | Activation | Permission Required |
| :--- | :--- | :--- | :--- |
| User Agent | `~/Library/LaunchAgents` | Current user login session | Standard user (no password) |
| Global Agent | `/Library/LaunchAgents` | Any user login session | Administrator authorization |
| Global Daemon | `/Library/LaunchDaemons` | System boot (background) | Administrator authorization |

### Requirements

- **OS**: macOS
- **Rust**: 1.91+ (latest stable Rust recommended, e.g. Rust 1.100+)

### Quick Start

```bash
git clone https://github.com/liangju126/launch-switch.git
cd launch-switch
cargo run
```

Run unit tests:

```bash
cargo test
```

### Notes

- Apple system items under `/System/Library/LaunchAgents` and `/System/Library/LaunchDaemons` are protected by SIP (System Integrity Protection) and are intentionally excluded.
- Some security or enterprise agents include WatchDog processes that may automatically restart the service after being stopped.

### License

Licensed under the [MIT License](LICENSE).
