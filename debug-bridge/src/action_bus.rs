use crate::models::{
    node_action_key, ActionRequest, ActionResult, DebugActionSpec, DebugActionTarget,
};
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;

pub type ActionHandler = Arc<dyn Fn(ActionRequest) -> ActionResult + Send + Sync>;

struct RegisteredAction {
    args: Vec<String>,
    summary: Option<String>,
    target_type: Option<String>,
    screen: Option<String>,
    handler: ActionHandler,
}

pub struct ActionBus {
    node_actions: RwLock<HashMap<String, RegisteredAction>>,
    intents: RwLock<HashMap<String, RegisteredAction>>,
}

impl Default for ActionBus {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionBus {
    pub fn new() -> Self {
        Self {
            node_actions: RwLock::new(HashMap::new()),
            intents: RwLock::new(HashMap::new()),
        }
    }

    pub fn register_node_action(
        &self,
        id: &str,
        action: &str,
        args: Vec<String>,
        summary: Option<String>,
        target_type: Option<String>,
        screen: Option<String>,
        handler: ActionHandler,
    ) {
        self.node_actions.write().insert(
            node_action_key(id, action),
            RegisteredAction {
                args,
                summary,
                target_type,
                screen,
                handler,
            },
        );
    }

    pub fn unregister_node_action(&self, id: &str, action: &str) {
        self.node_actions.write().remove(&node_action_key(id, action));
    }

    pub fn register_intent(
        &self,
        name: &str,
        args: Vec<String>,
        summary: Option<String>,
        handler: ActionHandler,
    ) {
        self.intents.write().insert(
            name.to_string(),
            RegisteredAction {
                args,
                summary,
                target_type: Some("Intent".into()),
                screen: None,
                handler,
            },
        );
    }

    pub fn unregister_intent(&self, name: &str) {
        self.intents.write().remove(name);
    }

    pub fn targets(&self, node_ids: &std::collections::HashSet<String>) -> Vec<DebugActionTarget> {
        let mut items = Vec::new();

        for (name, registered) in self.intents.read().iter() {
            items.push(DebugActionTarget {
                target_id: name.clone(),
                target_type: registered.target_type.clone(),
                screen: registered.screen.clone(),
                actions: vec![DebugActionSpec {
                    name: "invoke".into(),
                    args: registered.args.clone(),
                    summary: registered
                        .summary
                        .clone()
                        .or_else(|| Some("invoke headless intent".into())),
                }],
            });
        }

        let mut node_targets: HashMap<String, DebugActionTarget> = HashMap::new();
        for (key, registered) in self.node_actions.read().iter() {
            let Some((id, action_name)) = key.split_once("::") else {
                continue;
            };
            if !node_ids.is_empty() && !node_ids.contains(id) {
                continue;
            }
            let entry = node_targets
                .entry(id.to_string())
                .or_insert_with(|| DebugActionTarget {
                    target_id: id.to_string(),
                    target_type: registered.target_type.clone(),
                    screen: registered.screen.clone(),
                    actions: Vec::new(),
                });
            entry.actions.push(DebugActionSpec {
                name: action_name.to_string(),
                args: registered.args.clone(),
                summary: registered.summary.clone(),
            });
        }

        items.extend(node_targets.into_values());
        items.sort_by(|a, b| a.target_id.cmp(&b.target_id));
        items
    }

    pub fn dispatch(&self, request: &ActionRequest, node_ids: &std::collections::HashSet<String>) -> ActionResult {
        if node_ids.contains(&request.target_id) {
            if let Some(registered) = self
                .node_actions
                .read()
                .get(&node_action_key(&request.target_id, &request.action))
            {
                return (registered.handler)(request.clone());
            }
        }

        if request.action == "invoke" {
            if let Some(registered) = self.intents.read().get(&request.target_id) {
                return (registered.handler)(request.clone());
            }
        }

        ActionResult::fail(format!(
            "unsupported action: {} on {}",
            request.action, request.target_id
        ))
    }
}
