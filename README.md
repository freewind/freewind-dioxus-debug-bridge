# freewind-dioxus-debug-bridge

Dioxus 版 Freewind Debug Bridge（Desktop / Android），协议对齐 [freewind-debug-bridge-web](https://github.com/freewind/freewind-debug-bridge-web) 的 TypeSpec 契约（`typespec/main.tsp` → `typespec/generated/openapi.yaml`）。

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

## 协议来源与类型生成

本仓不再维护独立 API 文档。唯一准绳在 sibling 仓 `freewind-debug-bridge-web`：

| 文件 | 用途 |
|------|------|
| `typespec/main.tsp` | 契约 SSOT（改协议先改这里） |
| `typespec/generated/openapi.yaml` | 给其他语言/工具消费 |

路径（本机）：

- `/Users/peng.li/workspace/freewind-debug-bridge-web/typespec/main.tsp`
- `/Users/peng.li/workspace/freewind-debug-bridge-web/typespec/generated/openapi.yaml`

协议变更流程：

1. 改 `freewind-debug-bridge-web/typespec/main.tsp`
2. 那边执行 `pnpm generate`
3. 本仓对齐 `debug-bridge/src/models.rs` 与 HTTP route 实现
4. 跑 `cargo test -p freewind-dioxus-debug-bridge --features embedded-server`

### 从 OpenAPI 生成 Rust 类型（对照用）

需要 Java 8+，安装 [OpenAPI Generator](https://openapi-generator.tech/) 后：

```bash
OPENAPI=/Users/peng.li/workspace/freewind-debug-bridge-web/typespec/generated/openapi.yaml

openapi-generator generate -i "$OPENAPI" -g rust -o /tmp/debug-bridge-rust \
  --global-property models,supportingFiles
```

只生成 model，不生成 HTTP client（本库自带 axum server）。生成物用于对照字段，禁止手改后当 SSOT。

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
