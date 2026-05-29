use crate::action_bus::ActionHandler;
use crate::bridge::DebugBridge;
use crate::models::{ActionRequest, ActionResult};
use dioxus::events::MouseEvent;
use std::sync::Arc;

pub fn register_dioxus_node_action<F>(
    bridge: Arc<DebugBridge>,
    id: &str,
    action: &str,
    args: &[&str],
    summary: Option<&str>,
    target_type: Option<&str>,
    screen: Option<&str>,
    handler: F,
) where
    F: Fn(ActionRequest) -> ActionResult + Send + Sync + 'static,
{
    bridge.register_node_action(
        id,
        action,
        args.iter().map(|arg| (*arg).to_string()).collect(),
        summary.map(str::to_string),
        target_type.map(str::to_string),
        screen.map(str::to_string),
        Arc::new(handler) as ActionHandler,
    );
}

pub fn register_dioxus_intent<F>(
    bridge: Arc<DebugBridge>,
    name: &str,
    summary: Option<&str>,
    handler: F,
) where
    F: Fn(ActionRequest) -> ActionResult + Send + Sync + 'static,
{
    bridge.register_intent(
        name,
        vec![],
        summary.map(str::to_string),
        Arc::new(handler) as ActionHandler,
    );
}

pub fn wrap_node_action<F>(
    bridge: Arc<DebugBridge>,
    id: impl Into<String>,
    action: impl Into<String>,
    screen: impl Into<String>,
    mut handler: F,
) -> impl FnMut(MouseEvent) + 'static
where
    F: FnMut() + 'static,
{
    let id = id.into();
    let action = action.into();
    let screen = screen.into();
    move |_event: MouseEvent| {
        bridge.log(
            action.as_str(),
            Some(id.as_str()),
            Some(format!("human {action} on {id}")),
            [(String::from("screen"), screen.clone())].into(),
        );
        handler();
    }
}
