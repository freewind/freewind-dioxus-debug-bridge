use crate::action_bus::ActionBus;
use crate::models::{
    ActionRequest, ActionResult, DebugActionTarget, DebugOperationsQuery, DebugOperationsResult,
    DebugSnapshot, DebugSnapshotQuery, OperationSource,
};
use crate::store::DebugBridgeStore;
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct DebugBridgeHandler {
    store: Arc<DebugBridgeStore>,
    action_bus: Arc<ActionBus>,
}

impl DebugBridgeHandler {
    pub fn new(store: Arc<DebugBridgeStore>, action_bus: Arc<ActionBus>) -> Self {
        Self { store, action_bus }
    }

    pub fn store(&self) -> &Arc<DebugBridgeStore> {
        &self.store
    }

    pub fn action_bus(&self) -> &Arc<ActionBus> {
        &self.action_bus
    }

    pub fn publish_snapshot(
        &self,
        screen_name: impl Into<String>,
        app_state: std::collections::BTreeMap<String, String>,
        nodes: Vec<crate::models::DebugNode>,
    ) {
        self.store
            .update_snapshot(screen_name, app_state, nodes);
    }

    pub fn record_human_operation(
        &self,
        action: impl Into<String>,
        target_id: Option<String>,
        text: Option<String>,
        dx: Option<f32>,
        dy: Option<f32>,
        success: Option<bool>,
        message: Option<String>,
        extra: std::collections::BTreeMap<String, String>,
    ) {
        self.store.record_operation(
            OperationSource::Human,
            action,
            target_id,
            text,
            dx,
            dy,
            success,
            message,
            extra,
        );
    }

    pub fn perform_action(
        &self,
        request: ActionRequest,
        timeout: Duration,
        dispatch: impl FnOnce(ActionRequest) -> ActionResult,
    ) -> ActionResult {
        let started = Instant::now();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| dispatch(request.clone())))
            .unwrap_or_else(|_| ActionResult {
                ok: false,
                message: "action panicked".into(),
                error_type: Some("panic".into()),
                duration_ms: None,
                timed_out: false,
            });

        let mut completed = if started.elapsed() > timeout {
            ActionResult {
                ok: false,
                message: format!("action timeout after {}ms", timeout.as_millis()),
                error_type: Some("TimeoutError".into()),
                duration_ms: Some(started.elapsed().as_millis() as u64),
                timed_out: true,
            }
        } else {
            result
        };

        if completed.duration_ms.is_none() {
            completed.duration_ms = Some(started.elapsed().as_millis() as u64);
        }

        let source = request
            .source
            .as_deref()
            .and_then(OperationSource::from_wire)
            .unwrap_or(OperationSource::Ai);

        let mut extra: std::collections::BTreeMap<String, String> = request
            .args
            .clone()
            .unwrap_or_default()
            .into_iter()
            .collect();
        if let Some(duration_ms) = completed.duration_ms {
            extra.insert("durationMs".into(), duration_ms.to_string());
        }
        if let Some(error_type) = &completed.error_type {
            extra.insert("errorType".into(), error_type.clone());
        }
        extra.insert("timedOut".into(), completed.timed_out.to_string());

        self.store.record_operation(
            source,
            request.action.clone(),
            Some(request.target_id.clone()),
            request.text.clone(),
            request.dx.map(|value| value as f32),
            request.dy.map(|value| value as f32),
            Some(completed.ok),
            Some(completed.message.clone()),
            extra,
        );

        completed
    }

    pub fn dispatch_action(&self, request: &ActionRequest) -> ActionResult {
        let node_ids: HashSet<_> = self
            .store
            .snapshot()
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .collect();
        self.action_bus.dispatch(request, &node_ids)
    }

    pub fn query_snapshot(&self, query: &DebugSnapshotQuery) -> DebugSnapshot {
        self.store.query_snapshot(query)
    }

    pub fn query_operations(&self, query: &DebugOperationsQuery) -> DebugOperationsResult {
        self.store.query_operations(query)
    }

    pub fn action_targets(&self) -> Vec<DebugActionTarget> {
        let node_ids: HashSet<_> = self
            .store
            .snapshot()
            .nodes
            .iter()
            .map(|node| node.id.clone())
            .collect();
        let snapshot = self.store.snapshot();
        let node_by_id: std::collections::HashMap<_, _> = snapshot
            .nodes
            .iter()
            .map(|node| (node.id.clone(), node))
            .collect();

        self.action_bus
            .targets(&node_ids)
            .into_iter()
            .map(|mut target| {
                if let Some(node) = node_by_id.get(&target.target_id) {
                    if target.target_type.is_none() {
                        target.target_type = Some(node.node_type.clone());
                    }
                    if target.screen.is_none() {
                        target.screen = Some(snapshot.screen_name.clone());
                    }
                }
                target
            })
            .collect()
    }
}
