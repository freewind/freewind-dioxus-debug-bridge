use crate::bridge::DebugBridge;
use crate::registry::DebugNodeRegistry;
use dioxus::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

// @rule 每帧同步 registry 版本与 appState 到 store
pub fn use_publish_dioxus_snapshot(
    bridge: Arc<DebugBridge>,
    registry: DebugNodeRegistry,
    screen_name: String,
    app_state: impl Fn() -> BTreeMap<String, String> + 'static,
) {
    let mut last_version = use_signal(|| registry.version());
    use_effect(move || {
        let version = registry.version();
        if version != last_version() {
            last_version.set(version);
        }
        bridge.publish_snapshot(
            screen_name.clone(),
            app_state(),
            registry.snapshot_nodes(),
        );
    });
}

#[cfg(feature = "embedded-server")]
pub fn use_process_pending_actions(bridge: Arc<DebugBridge>) {
    use_effect(move || {
        bridge.process_pending_actions();
    });
}

pub fn use_debug_bridge_tick(bridge: Arc<DebugBridge>, registry: DebugNodeRegistry, screen_name: String, app_state: impl Fn() -> BTreeMap<String, String> + 'static) {
    #[cfg(feature = "embedded-server")]
    use_process_pending_actions(bridge.clone());
    use_publish_dioxus_snapshot(bridge, registry, screen_name, app_state);
}
