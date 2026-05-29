use crate::bridge::DebugBridge;
use crate::registry::DebugNodeRegistry;
use dioxus::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

// @rule 每帧同步 registry 版本与 appState 到 store，并 drain 远端 action 队列
pub fn use_debug_bridge_tick(
    bridge: Arc<DebugBridge>,
    registry: DebugNodeRegistry,
    screen_name: String,
    app_state: impl Fn() -> BTreeMap<String, String> + 'static,
) {
    let mut tick = use_signal(|| 0u64);

    use_future(move || async move {
        loop {
            tokio::time::sleep(Duration::from_millis(50)).await;
            tick.set(tick() + 1);
        }
    });

    let _ = tick();
    #[cfg(feature = "embedded-server")]
    bridge.process_pending_actions();

    bridge.publish_snapshot(
        screen_name.clone(),
        app_state(),
        registry.snapshot_nodes(),
    );
}
