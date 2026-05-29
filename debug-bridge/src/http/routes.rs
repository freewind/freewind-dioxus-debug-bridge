use crate::action_queue::ActionQueue;
use crate::handler::DebugBridgeHandler;
use crate::models::{
    ActionCatalogQuery, ActionRequest, ActionResult, DebugActionSpec, DebugActionTarget,
    DebugBounds, DebugNode, DebugOperation, DebugSnapshotQuery, LogsQueryParams,
    StateQueryParams, ALL_NODE_FIELDS, COMPACT_NODE_FIELDS,
};
use crate::store::DebugBridgeStore;
use crate::time::{format_epoch_ms, now_wire_time, parse_wire_time};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use tower_http::cors::{Any, CorsLayer};

pub const ACTION_TIMEOUT: Duration = Duration::from_millis(3_000);

#[derive(Clone)]
pub struct HttpBridgeState {
    pub handler: Arc<DebugBridgeHandler>,
    pub runtime: Arc<SharedBridgeRuntime>,
}

pub fn build_router(state: HttpBridgeState) -> Router {
    Router::new()
        .route("/meta", get(meta))
        .route("/help", get(help))
        .route("/action", get(action_catalog).post(action_execute))
        .route("/logs", get(logs_get).delete(logs_delete))
        .route("/state", get(state_get))
        .route("/snapshot", get(snapshot_get))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .with_state(state)
}

async fn meta(State(state): State<HttpBridgeState>) -> Response {
    let handler = state.handler.clone();
    respond_json(move || {
        let store = handler.store();
        json!({
            "appName": store.app_name(),
            "buildVersion": store.build_version(),
        })
    })
    .await
}

async fn help(State(state): State<HttpBridgeState>) -> Response {
    let handler = state.handler.clone();
    respond_json(move || {
        let store = handler.store();
        let snapshot = store.snapshot();
        let targets = handler.action_targets();
        let operations = store.operations();
        json!({
            "appName": snapshot.app_name,
            "consoleTitle": store.console_title(),
            "screenName": snapshot.screen_name,
            "serverTime": now_wire_time(),
            "capabilities": ["meta", "action", "logs", "state", "snapshot"],
            "counts": {
                "actionTargetCount": targets.len(),
                "logCount": operations.len(),
                "stateKeyCount": snapshot.app_state.len(),
                "snapshotNodeCount": snapshot.nodes.len(),
            },
            "endpoints": help_endpoints(),
            "examples": [
                "GET /meta",
                "GET /help",
                "GET /action",
                "GET /logs",
                "GET /snapshot?targetId=save_button&scope=branchToRoot&fields=id,type,text,bounds",
                "POST /action {\"action\":\"click\",\"targetId\":\"save_button\"}",
            ],
        })
    })
    .await
}

fn help_endpoints() -> Value {
    json!([
        {"method":"GET","path":"/meta","summary":"return app identity and build version"},
        {"method":"GET","path":"/help","summary":"return dynamic full help for AI"},
        {"method":"GET","path":"/action","summary":"show executable targets and actions","queryFields":["targetId","action","screen"]},
        {"method":"POST","path":"/action","summary":"trigger one concrete action","bodyFields":["action","targetId","text","dx","dy","args","source"]},
        {"method":"GET","path":"/logs","summary":"show log summary or query matching logs","queryFields":["event","level","source","targetId","screen","from","to","limit","keyword"]},
        {"method":"DELETE","path":"/logs","summary":"delete all existing logs"},
        {"method":"GET","path":"/state","summary":"show state summary or query state values","queryFields":["keys","targetId","scope"]},
        {"method":"GET","path":"/snapshot","summary":"show tree summary or query node snapshot","queryFields":["targetId","scope","depth","types","textKeyword","fields","limit"]},
    ])
}

#[derive(Debug, Default, Deserialize)]
struct ActionCatalogParams {
    target_id: Option<String>,
    action: Option<String>,
    screen: Option<String>,
}

async fn action_catalog(
    State(state): State<HttpBridgeState>,
    Query(params): Query<ActionCatalogParams>,
) -> Response {
    let handler = state.handler.clone();
    respond_json(move || {
        let query = ActionCatalogQuery {
            target_id: params.target_id.clone(),
            action: params.action.clone(),
            screen: params.screen.clone(),
        };
        build_action_catalog(&handler, &query)
    })
    .await
}

async fn action_execute(
    State(state): State<HttpBridgeState>,
    Json(request): Json<ActionRequest>,
) -> Response {
    if request.action.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "accepted": false,
                "message": "missing action",
                "errorType": "BadRequest",
            })),
        )
            .into_response();
    }
    if request.target_id.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "accepted": false,
                "message": "missing targetId",
                "errorType": "BadRequest",
            })),
        )
            .into_response();
    }

    let runtime = state.runtime.clone();
    let rx = runtime.queue_action(request.clone());
    let result = match tokio::time::timeout(ACTION_TIMEOUT, rx).await {
        Ok(Ok(result)) => result,
        Ok(Err(_)) => ActionResult::fail("action channel closed"),
        Err(_) => ActionResult {
            ok: false,
            message: format!("action timeout after {}ms", ACTION_TIMEOUT.as_millis()),
            error_type: Some("TimeoutError".into()),
            duration_ms: Some(ACTION_TIMEOUT.as_millis() as u64),
            timed_out: true,
        },
    };
    (StatusCode::OK, Json(action_result_json(&request, &result))).into_response()
}

#[derive(Debug, Default, Deserialize)]
struct LogsParams {
    event: Option<String>,
    level: Option<String>,
    source: Option<String>,
    target_id: Option<String>,
    screen: Option<String>,
    from: Option<String>,
    to: Option<String>,
    limit: Option<usize>,
    keyword: Option<String>,
    after_seq: Option<u64>,
}

async fn logs_get(
    State(state): State<HttpBridgeState>,
    Query(params): Query<LogsParams>,
) -> Response {
    let has_query = params.event.is_some()
        || params.level.is_some()
        || params.source.is_some()
        || params.target_id.is_some()
        || params.screen.is_some()
        || params.from.is_some()
        || params.to.is_some()
        || params.limit.is_some()
        || params.keyword.is_some()
        || params.after_seq.is_some();

    let handler = state.handler.clone();
    respond_json(move || {
        if has_query {
            build_logs_query(handler.store(), &LogsQueryParams {
                event: params.event.clone(),
                level: params.level.clone(),
                source: params.source.clone(),
                target_id: params.target_id.clone(),
                screen: params.screen.clone(),
                from: params.from.clone(),
                to: params.to.clone(),
                keyword: params.keyword.clone(),
                after_seq: params.after_seq,
                limit: params.limit,
            })
        } else {
            build_logs_summary(handler.store())
        }
    })
    .await
}

async fn logs_delete(State(state): State<HttpBridgeState>) -> Response {
    let handler = state.handler.clone();
    respond_json(move || {
        let cleared = handler.store().clear_operations();
        json!({
            "accepted": true,
            "message": "cleared",
            "clearedCount": cleared,
        })
    })
    .await
}

#[derive(Debug, Default, Deserialize)]
struct StateParams {
    keys: Option<String>,
    target_id: Option<String>,
    scope: Option<String>,
}

async fn state_get(
    State(state): State<HttpBridgeState>,
    Query(params): Query<StateParams>,
) -> Response {
    let has_query = params.keys.is_some() || params.target_id.is_some() || params.scope.is_some();
    let handler = state.handler.clone();
    respond_json(move || {
        if has_query {
            build_state_query(
                handler.store(),
                &StateQueryParams {
                    keys: split_csv(params.keys.as_deref()).into_iter().collect(),
                    target_id: params.target_id.clone(),
                    scope: params.scope.clone().unwrap_or_else(|| "app".into()),
                },
            )
        } else {
            build_state_summary(handler.store())
        }
    })
    .await
}

#[derive(Debug, Default, Deserialize)]
pub struct SnapshotParams {
    target_id: Option<String>,
    scope: Option<String>,
    depth: Option<usize>,
    types: Option<String>,
    text_keyword: Option<String>,
    visible: Option<bool>,
    enabled: Option<bool>,
    clickable: Option<bool>,
    fields: Option<String>,
    limit: Option<usize>,
}

async fn snapshot_get(
    State(state): State<HttpBridgeState>,
    Query(params): Query<SnapshotParams>,
) -> Response {
    let has_query = params.target_id.is_some()
        || params.scope.is_some()
        || params.depth.is_some()
        || params.types.is_some()
        || params.text_keyword.is_some()
        || params.visible.is_some()
        || params.enabled.is_some()
        || params.clickable.is_some()
        || params.fields.is_some()
        || params.limit.is_some();

    let handler = state.handler.clone();
    respond_json(move || {
        if has_query {
            let query = parse_snapshot_query(&params);
            let node_fields: HashSet<String> = split_csv(params.fields.as_deref())
                .into_iter()
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            let node_fields = if node_fields.is_empty() {
                COMPACT_NODE_FIELDS.iter().map(|s| s.to_string()).collect()
            } else {
                node_fields
            };
            let snapshot = handler.query_snapshot(&query);
            let enabled_filter = params.enabled;
            let nodes: Vec<_> = snapshot
                .nodes
                .into_iter()
                .filter(|node| enabled_filter.is_none_or(|enabled| node.enabled == enabled))
                .map(|node| node_to_json(&node, &node_fields))
                .collect();
            json!({
                "screen": snapshot.screen_name,
                "nodes": nodes,
            })
        } else {
            build_snapshot_summary(handler.store())
        }
    })
    .await
}

pub fn build_action_catalog(handler: &DebugBridgeHandler, query: &ActionCatalogQuery) -> Value {
    let items: Vec<_> = handler
        .action_targets()
        .into_iter()
        .filter_map(|mut target| {
            target.actions.retain(|action| {
                query.action.as_ref().is_none_or(|name| &action.name == name)
            });
            let matched = query.target_id.as_ref().is_none_or(|id| &target.target_id == id)
                && query.screen.as_ref().is_none_or(|screen| target.screen.as_deref() == Some(screen.as_str()))
                && !target.actions.is_empty();
            matched.then_some(target_to_json(&target))
        })
        .collect();

    json!({
        "summary": {
            "targetCount": items.len(),
            "actionCount": items.iter().filter_map(|item| item.get("actions")).map(|actions| actions.as_array().map(|a| a.len()).unwrap_or(0)).sum::<usize>(),
        },
        "items": items,
    })
}

fn target_to_json(target: &DebugActionTarget) -> Value {
    json!({
        "targetId": target.target_id,
        "targetType": target.target_type,
        "screen": target.screen,
        "actions": target.actions.iter().map(|spec| action_spec_to_json(&target.target_id, spec)).collect::<Vec<_>>(),
    })
}

fn action_spec_to_json(target_id: &str, spec: &DebugActionSpec) -> Value {
    json!({
        "name": spec.name,
        "args": spec.args,
        "summary": spec.summary,
        "example": {
            "action": spec.name,
            "targetId": target_id,
        },
    })
}

fn action_result_json(request: &ActionRequest, result: &ActionResult) -> Value {
    if result.ok {
        json!({
            "accepted": true,
            "message": result.message,
            "action": request.action,
            "targetId": request.target_id,
            "durationMs": result.duration_ms,
        })
    } else {
        json!({
            "accepted": false,
            "message": result.message,
            "errorType": result.error_type,
            "timedOut": result.timed_out,
            "durationMs": result.duration_ms,
        })
    }
}

pub fn build_logs_summary(store: &DebugBridgeStore) -> Value {
    let operations = store.operations();
    let mut level_counts: HashMap<String, usize> = HashMap::new();
    let mut source_counts: HashMap<String, usize> = HashMap::new();
    let mut event_counts: HashMap<String, usize> = HashMap::new();
    for operation in &operations {
        *level_counts
            .entry(crate::models::operation_level(operation))
            .or_default() += 1;
        *source_counts
            .entry(operation.source.wire_value().to_string())
            .or_default() += 1;
        *event_counts.entry(operation.action.clone()).or_default() += 1;
    }
    let mut top_events: Vec<_> = event_counts.into_iter().collect();
    top_events.sort_by(|a, b| b.1.cmp(&a.1));
    top_events.truncate(10);

    json!({
        "summary": {
            "total": operations.len(),
            "timeRange": {
                "from": operations.first().map(|op| format_epoch_ms(op.created_at_epoch_ms)),
                "to": operations.last().map(|op| format_epoch_ms(op.created_at_epoch_ms)),
            },
            "levelCounts": level_counts,
            "sourceCounts": source_counts,
            "eventCountsTop": top_events.into_iter().collect::<HashMap<_, _>>(),
        }
    })
}

pub fn build_logs_query(store: &DebugBridgeStore, query: &LogsQueryParams) -> Value {
    let limit = query.limit.unwrap_or(20);
    let filtered: Vec<_> = store
        .operations()
        .into_iter()
        .filter(|operation| query.after_seq.is_none_or(|after| operation.seq > after))
        .filter(|operation| query.event.as_ref().is_none_or(|event| &operation.action == event))
        .filter(|operation| {
            query
                .level
                .as_ref()
                .is_none_or(|level| crate::models::operation_level(operation) == *level)
        })
        .filter(|operation| {
            query
                .source
                .as_ref()
                .is_none_or(|source| operation.source.wire_value() == source)
        })
        .filter(|operation| {
            query
                .target_id
                .as_ref()
                .is_none_or(|target_id| operation.target_id.as_deref() == Some(target_id.as_str()))
        })
        .filter(|operation| {
            query
                .screen
                .as_ref()
                .is_none_or(|screen| operation.screen_name == *screen)
        })
        .filter(|operation| {
            query.from.as_ref().and_then(|from| parse_wire_time(from)).is_none_or(|from_ms| {
                operation.created_at_epoch_ms >= from_ms
            })
        })
        .filter(|operation| {
            query.to.as_ref().and_then(|to| parse_wire_time(to)).is_none_or(|to_ms| {
                operation.created_at_epoch_ms <= to_ms
            })
        })
        .filter(|operation| {
            query
                .keyword
                .as_ref()
                .is_none_or(|keyword| crate::models::operation_matches_keyword(operation, keyword))
        })
        .take(limit)
        .map(|operation| operation_to_log_json(&operation))
        .collect();

    json!({
        "items": filtered,
        "nextAfterSeq": filtered.last().and_then(|item| item.get("seq")).and_then(|v| v.as_u64()).unwrap_or(query.after_seq.unwrap_or(0)),
    })
}

fn operation_to_log_json(operation: &DebugOperation) -> Value {
    let mut data = operation.extra.clone();
    if let Some(target_type) = &operation.target_type {
        data.insert("targetType".into(), target_type.clone());
    }
    if let Some(target_text) = &operation.target_text {
        data.insert("targetText".into(), target_text.clone());
    }
    if let Some(text) = &operation.text {
        data.insert("text".into(), text.clone());
    }
    if let Some(success) = operation.success {
        data.insert("accepted".into(), success.to_string());
    }
    json!({
        "seq": operation.seq,
        "time": format_epoch_ms(operation.created_at_epoch_ms),
        "source": operation.source.wire_value(),
        "level": crate::models::operation_level(operation),
        "event": operation.action,
        "targetId": operation.target_id,
        "summary": operation.message,
        "data": data,
    })
}

pub fn build_state_summary(store: &DebugBridgeStore) -> Value {
    let snapshot = store.snapshot();
    let target_states = store.target_states();
    json!({
        "summary": {
            "appStateKeys": snapshot.app_state.iter().map(|(key, sample)| json!({"key": key, "sample": sample})).collect::<Vec<_>>(),
            "targetStateTargets": target_states.keys().cloned().collect::<Vec<_>>(),
        }
    })
}

pub fn build_state_query(store: &DebugBridgeStore, query: &StateQueryParams) -> Value {
    let app_state = store.snapshot().app_state;
    let app_state = if query.keys.is_empty() {
        app_state
    } else {
        app_state
            .into_iter()
            .filter(|(key, _)| query.keys.contains(key))
            .collect()
    };
    let target_state = query
        .target_id
        .as_ref()
        .and_then(|id| store.target_states().get(id).cloned())
        .unwrap_or_default();

    let mut body = serde_json::Map::new();
    if query.scope == "app" || query.scope == "branch" {
        body.insert("appState".into(), json!(app_state));
    }
    if query.scope == "target" || query.scope == "branch" {
        body.insert("targetState".into(), json!(target_state));
    }
    Value::Object(body)
}

pub fn build_snapshot_summary(store: &DebugBridgeStore) -> Value {
    let snapshot = store.snapshot();
    let mut type_counts: HashMap<String, usize> = HashMap::new();
    for node in &snapshot.nodes {
        *type_counts.entry(node.node_type.clone()).or_default() += 1;
    }
    json!({
        "summary": {
            "screen": snapshot.screen_name,
            "nodeCount": snapshot.nodes.len(),
            "rootIds": snapshot.nodes.iter().filter(|node| node.parent_id.is_none()).map(|node| &node.id).collect::<Vec<_>>(),
            "typeCounts": type_counts,
            "clickableCount": snapshot.nodes.iter().filter(|node| node.clickable).count(),
        },
        "fieldCatalog": ALL_NODE_FIELDS,
        "examples": [
            "/snapshot?targetId=save_button&scope=self",
            "/snapshot?targetId=save_button&scope=branchToRoot&fields=id,type,text,bounds",
            "/snapshot?types=Button&clickable=true&limit=20",
        ],
    })
}

pub fn parse_snapshot_query(params: &SnapshotParams) -> DebugSnapshotQuery {
    let scope = params.scope.as_deref();
    let depth = params.depth;
    let descendant_depth = match scope {
        Some("children") => depth.unwrap_or(1),
        Some("subtree") => depth.unwrap_or(32),
        _ => 0,
    };
    let include_ancestors = matches!(scope, Some("parent" | "ancestors" | "branchToRoot"));
    let ancestor_depth = match scope {
        Some("parent") => Some(1),
        Some("ancestors") | Some("branchToRoot") => depth,
        _ => None,
    };
    let has_node_scope = scope.is_some() && scope != Some("all");
    DebugSnapshotQuery {
        node_ids: params
            .target_id
            .clone()
            .filter(|_| has_node_scope)
            .into_iter()
            .collect(),
        include_ancestors,
        ancestor_depth,
        descendant_depth,
        visible_only: params.visible.unwrap_or(false),
        clickable_only: params.clickable.unwrap_or(false),
        types: split_csv(params.types.as_deref()).into_iter().collect(),
        text_query: params.text_keyword.clone(),
        limit: params.limit,
        ..Default::default()
    }
}

fn node_to_json(node: &DebugNode, fields: &HashSet<String>) -> Value {
    let mut obj = serde_json::Map::new();
    if fields.contains("id") {
        obj.insert("id".into(), json!(node.id));
    }
    if fields.contains("parentId") {
        obj.insert("parentId".into(), json!(node.parent_id));
    }
    if fields.contains("type") {
        obj.insert("type".into(), json!(node.node_type));
    }
    if fields.contains("text") {
        obj.insert("text".into(), json!(node.text));
    }
    if fields.contains("role") {
        obj.insert("role".into(), json!(node.role));
    }
    if fields.contains("backgroundColor") {
        obj.insert("backgroundColor".into(), json!(node.background_color));
    }
    if fields.contains("contentColor") {
        obj.insert("contentColor".into(), json!(node.content_color));
    }
    if fields.contains("visible") {
        obj.insert("visible".into(), json!(node.visible));
    }
    if fields.contains("enabled") {
        obj.insert("enabled".into(), json!(node.enabled));
    }
    if fields.contains("clickable") {
        obj.insert("clickable".into(), json!(node.clickable));
    }
    if fields.contains("value") {
        obj.insert("value".into(), json!(node.value));
    }
    if fields.contains("extra") {
        obj.insert("extra".into(), json!(node.extra));
    }
    if fields.contains("bounds") {
        obj.insert(
            "bounds".into(),
            node.bounds.as_ref().map(bounds_to_json).unwrap_or(Value::Null),
        );
    }
    Value::Object(obj)
}

fn bounds_to_json(bounds: &DebugBounds) -> Value {
    json!({
        "left": bounds.left,
        "top": bounds.top,
        "width": bounds.width,
        "height": bounds.height,
    })
}

fn split_csv(value: Option<&str>) -> Vec<String> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

async fn respond_json(build: impl FnOnce() -> Value + Send + 'static) -> Response {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(build)) {
        Ok(value) => (StatusCode::OK, Json(value)).into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "accepted": false,
                "errorType": "panic",
                "message": "route error: panic",
            })),
        )
            .into_response(),
    }
}

pub struct SharedBridgeRuntime {
    pub handler: Arc<DebugBridgeHandler>,
    pub action_queue: Arc<ActionQueue>,
}

impl SharedBridgeRuntime {
    pub fn new(handler: Arc<DebugBridgeHandler>) -> Self {
        Self {
            handler,
            action_queue: Arc::new(ActionQueue::new()),
        }
    }

    pub fn queue_action(&self, request: ActionRequest) -> tokio::sync::oneshot::Receiver<ActionResult> {
        let (_id, rx) = self.action_queue.enqueue(request);
        rx
    }

    pub fn drain_pending(&self) -> Vec<(ActionRequest, tokio::sync::oneshot::Sender<ActionResult>)> {
        self.action_queue.drain_for_local_dispatch()
    }

    pub fn list_pending(&self) -> Vec<(u64, ActionRequest)> {
        self.action_queue.list_for_remote_dispatch()
    }

    pub fn complete_remote(&self, id: u64, result: ActionResult) -> bool {
        self.action_queue.complete(id, result)
    }
}
