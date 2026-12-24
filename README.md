# LaunchSwitch (`launch-switch`)

A native macOS startup items manager (`LaunchAgents` & `LaunchDaemons`) built with Rust and [`longbridge/gpui-kit`](https://github.com/longbridge/gpui-kit) (`gpui-kit = "1.1.0"`).

## Features

- Scans macOS startup items from:
  - `~/Library/LaunchAgents` (`User Agent` / 用户代理)
  - `/Library/LaunchAgents` (`Global Agent` / 全局代理)
  - `/Library/LaunchDaemons` (`Global Daemon` / 系统守护进程)
- Parses XML and binary `.plist` files and reads `launchctl print-disabled` overrides
- Search by label, program, or `.plist` path, and filter by scope
- Colorful `Switch` toggles for enabling/disabling startup items:
  - `User Agent` toggles directly under the current user
  - `Global Agent` and `Global Daemon` prompt for macOS administrator authorization
- Built-in Settings sheet with Chinese (`简体中文`) / English language switch, Light / Dark theme switch, scope legend, and version display (`v1.0.0`)
- Automatic exit when the last window closes

## Requirements

- macOS
- Rust 1.91+ (latest stable Rust recommended, e.g. Rust 1.100+)

## Run

```bash
cargo run
```
