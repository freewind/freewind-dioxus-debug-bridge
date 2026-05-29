# freewind-dioxus-debug-bridge

Dioxus 版 Freewind Debug Bridge（Desktop / Android），协议对齐 [freewind-debug-bridge-web](https://github.com/freewind/freewind-debug-bridge-web) 的 `api-spec.ts`。

Web 目标不走 bridge → AI 用 Playwright/PinchTab 直接操作浏览器即可。

## 结构

```
freewind-dioxus-debug-bridge/
├── debug-bridge/        # 库：DebugBridge / DebugNodeRegistry / HTTP 8 路由
├── demo-shared/         # 共享 Demo UI + DemoState
├── demo-desktop/        # Desktop demo（内嵌 HTTP :8787）
└── demo-android/        # Android demo（内嵌 HTTP :8787）
```

## 快速开始

### Desktop

```bash
cargo run -p demo-desktop
# 或
dx serve --platform desktop -p demo-desktop
```

调试台 base URL：`http://127.0.0.1:8787`

### Android

```bash
cargo run -p demo-android
# 或
dx serve --platform android -p demo-android

adb forward tcp:8787 tcp:8787
```

## 库接入

```rust
use freewind_dioxus_debug_bridge::{DebugBridge, DebugNodeRegistry};
use freewind_dioxus_debug_bridge::dioxus::node::DebugNode;
use freewind_dioxus_debug_bridge::dioxus::typed::debug_button_spec;
use freewind_dioxus_debug_bridge::dioxus::snapshot::use_debug_bridge_tick;

let bridge = Arc::new(DebugBridge::new("My App", "127.0.0.1", 8787));
bridge.start();

let registry = DebugNodeRegistry::new();
use_debug_bridge_tick(bridge.clone(), registry.clone(), "MainScreen".into(), || app_state());
```

## HTTP 接口

- `GET /meta` `GET /help`
- `GET /action` `POST /action`
- `GET /logs` `DELETE /logs`
- `GET /state` `GET /snapshot`

协议变更须同步 `freewind-debug-bridge-web/src/api-spec.ts`。

## Features

| Feature | 说明 |
|---------|------|
| `embedded-server` | axum HTTP（默认开启） |
| `dioxus-desktop` | Desktop Dioxus 集成 |
| `dioxus-android` | Android Dioxus 集成 |

## 测试

```bash
cargo test -p freewind-dioxus-debug-bridge --features embedded-server
```
