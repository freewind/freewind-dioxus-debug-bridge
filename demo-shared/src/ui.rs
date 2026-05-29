use crate::state::DemoState;
use dioxus::prelude::*;
use freewind_dioxus_debug_bridge::bridge::DebugBridge;
use freewind_dioxus_debug_bridge::dioxus::action::{register_dioxus_intent, register_dioxus_node_action, wrap_node_action};
use freewind_dioxus_debug_bridge::dioxus::node::DebugNode;
use freewind_dioxus_debug_bridge::dioxus::snapshot::use_debug_bridge_tick;
use freewind_dioxus_debug_bridge::dioxus::typed::{
    debug_button_spec, debug_column_spec, debug_switch_spec, debug_text_field_spec, debug_text_spec,
};
use freewind_dioxus_debug_bridge::models::ActionResult;
use freewind_dioxus_debug_bridge::DebugNodeRegistry;
use std::collections::BTreeMap;
use std::sync::Arc;

const SCREEN: &str = "DemoScreen";

#[component]
pub fn DemoApp(bridge: Arc<DebugBridge>, state: DemoState, registry: DebugNodeRegistry) -> Element {
    let mut keyword = use_signal(|| state.keyword());
    let mut enabled = use_signal(|| state.enabled());
    let mut save_count = use_signal(|| state.save_count());
    let mut status = use_signal(|| state.status());

    if keyword() != state.keyword() {
        keyword.set(state.keyword());
    }
    if enabled() != state.enabled() {
        enabled.set(state.enabled());
    }
    if save_count() != state.save_count() {
        save_count.set(state.save_count());
    }
    if status() != state.status() {
        status.set(state.status());
    }

    use_debug_bridge_tick(
        bridge.clone(),
        registry.clone(),
        SCREEN.to_string(),
        move || {
            BTreeMap::from([
                ("enabled".into(), enabled().to_string()),
                ("keyword".into(), keyword()),
                ("keywordLength".into(), keyword().len().to_string()),
                ("saveCount".into(), save_count().to_string()),
                ("status".into(), status()),
            ])
        },
    );

    use_effect({
        let bridge = bridge.clone();
        let state = state.clone();
        move || {
            let bridge_for_keyword = bridge.clone();
            let state_for_keyword = state.clone();
            register_dioxus_node_action(
                bridge.clone(),
                "keyword_input",
                "input",
                &["text"],
                Some("set keyword text"),
                Some("TextField"),
                Some(SCREEN),
                move |req| {
                    let text = req.text.unwrap_or_default();
                    state_for_keyword.set_keyword(text.clone());
                    bridge_for_keyword.log(
                        "input",
                        Some("keyword_input"),
                        Some("ai changed keyword".into()),
                        BTreeMap::from([
                            ("value".into(), text.clone()),
                            ("length".into(), text.len().to_string()),
                            ("source".into(), "ai".into()),
                        ]),
                    );
                    ActionResult::ok("accepted")
                },
            );

            let state_for_switch = state.clone();
            register_dioxus_node_action(
                bridge.clone(),
                "enabled_switch",
                "setChecked",
                &["checked"],
                Some("toggle enabled flag"),
                Some("Switch"),
                Some(SCREEN),
                move |req| {
                    let checked = req
                        .args
                        .as_ref()
                        .and_then(|args| args.get("checked"))
                        .map(|value| value == "true")
                        .or_else(|| req.text.as_deref().map(|value| value == "true"))
                        .unwrap_or(true);
                    state_for_switch.set_enabled(checked);
                    ActionResult::ok("checked updated")
                },
            );

            let bridge_for_save = bridge.clone();
            let state_for_save = state.clone();
            register_dioxus_node_action(
                bridge.clone(),
                "save_button",
                "click",
                &[],
                Some("trigger demo save flow"),
                Some("Button"),
                Some(SCREEN),
                move |_| {
                    bridge_for_save.log(
                        "action_handler_entered",
                        Some("save_button"),
                        Some("ai action entered save handler".into()),
                        BTreeMap::new(),
                    );
                    if state_for_save.on_save() {
                        ActionResult::ok("accepted")
                    } else {
                        ActionResult::fail("save blocked")
                    }
                },
            );

            let state_for_reset = state.clone();
            register_dioxus_intent(
                bridge.clone(),
                "reset_all",
                Some("reset demo state"),
                move |_| {
                    state_for_reset.reset();
                    ActionResult::ok("reset")
                },
            );
        }
    });

    bridge.publish_target_state(
        "keyword_input",
        BTreeMap::from([
            ("value".into(), keyword()),
            ("length".into(), keyword().len().to_string()),
        ]),
    );

    rsx! {
        link { rel: "stylesheet", href: DEMO_CSS }

        DebugNode {
            registry: registry.clone(),
            spec: debug_column_spec("screen_root", None),
            div { class: "demo-root",
                DebugNode {
                    registry: registry.clone(),
                    spec: debug_text_spec("title_text", "Freewind Dioxus Debug Bridge", Some("screen_root".into())),
                    h1 { "Freewind Dioxus Debug Bridge" }
                }

                DebugNode {
                    registry: registry.clone(),
                    spec: debug_text_spec("status_text", status(), Some("screen_root".into())),
                    p { class: "demo-status", "Status: {status()}" }
                }

                DebugNode {
                    registry: registry.clone(),
                    spec: debug_text_field_spec(
                        "keyword_input",
                        keyword(),
                        Some("screen_root".into()),
                        Some("Keyword".into()),
                        true,
                    ),
                    label { class: "demo-label",
                        "Keyword"
                        input {
                            class: "demo-input",
                            value: "{keyword()}",
                            oninput: {
                                let bridge = bridge.clone();
                                let state = state.clone();
                                move |event| {
                                    let value = event.value();
                                    state.set_keyword(value.clone());
                                    keyword.set(value.clone());
                                    bridge.log(
                                        "input",
                                        Some("keyword_input"),
                                        Some("keyword changed".into()),
                                        BTreeMap::from([
                                            ("value".into(), value.clone()),
                                            ("length".into(), value.len().to_string()),
                                        ]),
                                    );
                                }
                            },
                        }
                    }
                }

                DebugNode {
                    registry: registry.clone(),
                    spec: debug_switch_spec(
                        "enabled_switch",
                        enabled(),
                        Some("screen_root".into()),
                        Some("Enabled".into()),
                        true,
                    ),
                    label { class: "demo-switch",
                        input {
                            r#type: "checkbox",
                            checked: enabled(),
                            onchange: {
                                let bridge = bridge.clone();
                                let state = state.clone();
                                move |event| {
                                    let checked = event.checked();
                                    state.set_enabled(checked);
                                    enabled.set(checked);
                                    bridge.log(
                                        "toggle",
                                        Some("enabled_switch"),
                                        None,
                                        BTreeMap::from([("checked".into(), checked.to_string())]),
                                    );
                                }
                            },
                        }
                        " Enabled"
                    }
                }

                div { class: "demo-actions",
                    DebugNode {
                        registry: registry.clone(),
                        spec: debug_button_spec("save_button", "Save", Some("screen_root".into()), enabled()),
                        button {
                            class: "demo-button",
                            disabled: !enabled(),
                            onclick: {
                                let bridge = bridge.clone();
                                let state = state.clone();
                                wrap_node_action(bridge, "save_button", "click", SCREEN, move || {
                                    if state.on_save() {
                                        status.set(state.status());
                                        save_count.set(state.save_count());
                                    }
                                })
                            },
                            "Save"
                        }
                    }

                    DebugNode {
                        registry: registry.clone(),
                        spec: debug_button_spec("reset_button", "Reset", Some("screen_root".into()), true),
                        button {
                            class: "demo-button demo-button--secondary",
                            onclick: {
                                let bridge = bridge.clone();
                                let state = state.clone();
                                move |_| {
                                    state.reset();
                                    keyword.set(String::new());
                                    enabled.set(true);
                                    save_count.set(0);
                                    status.set(state.status());
                                    bridge.log(
                                        "click",
                                        Some("reset_button"),
                                        Some("manual reset".into()),
                                        BTreeMap::from([("screen".into(), SCREEN.into())]),
                                    );
                                }
                            },
                            "Reset"
                        }
                    }
                }

                p { class: "demo-meta", "saveCount: {save_count()}" }
            }
        }
    }
}

const DEMO_CSS: &str = r#"
.demo-root { font-family: system-ui, sans-serif; padding: 24px; max-width: 640px; margin: 0 auto; }
.demo-status { color: #444; }
.demo-label { display: block; margin: 12px 0 6px; }
.demo-input { width: 100%; padding: 8px; box-sizing: border-box; }
.demo-switch { display: block; margin: 12px 0; }
.demo-actions { display: flex; gap: 12px; margin-top: 16px; }
.demo-button { padding: 8px 16px; cursor: pointer; }
.demo-button--secondary { background: #f3f3f3; }
.demo-meta { margin-top: 16px; color: #666; }
"#;
