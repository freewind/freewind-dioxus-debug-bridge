use demo_shared::{DemoApp, DemoState};
use dioxus::prelude::*;
use freewind_dioxus_debug_bridge::DebugBridge;
use freewind_dioxus_debug_bridge::DebugNodeRegistry;
use std::sync::Arc;

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let bridge = use_hook(|| Arc::new(DebugBridge::new("Dioxus Demo Desktop", "127.0.0.1", 8787)));
    let state = use_hook(DemoState::default);
    let registry = use_hook(DebugNodeRegistry::new);

    use_effect({
        let bridge = bridge.clone();
        move || {
            bridge.start();
        }
    });

    use_drop({
        let bridge = bridge.clone();
        move || {
            bridge.stop();
        }
    });

    rsx! {
        DemoApp { bridge: bridge.clone(), state: state.clone(), registry: registry.clone() }
    }
}
