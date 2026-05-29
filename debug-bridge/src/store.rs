use crate::models::{
    DebugNode, DebugOperation, DebugOperationsQuery, DebugOperationsResult, DebugSnapshot,
    DebugSnapshotQuery, OperationSource,
};
use crate::time::now_epoch_ms;
use parking_lot::RwLock;
use std::collections::{BTreeMap, HashMap, HashSet};

const LOG_LIMIT: usize = 200;

pub struct DebugBridgeStore {
    app_name: String,
    console_title: Option<String>,
    host: String,
    port: u16,
    build_version: RwLock<i32>,
    snapshot: RwLock<DebugSnapshot>,
    operations: RwLock<Vec<DebugOperation>>,
    target_states: RwLock<HashMap<String, BTreeMap<String, String>>>,
    next_operation_seq: RwLock<u64>,
}

impl DebugBridgeStore {
    pub fn new(
        app_name: impl Into<String>,
        console_title: Option<String>,
        host: impl Into<String>,
        port: u16,
    ) -> Self {
        let app_name = app_name.into();
        let host = host.into();
        Self {
            console_title,
            host: host.clone(),
            port,
            build_version: RwLock::new(0),
            snapshot: RwLock::new(DebugSnapshot {
                app_name: app_name.clone(),
                screen_name: "Booting".to_string(),
                component_count: 0,
                server_host: host,
                server_port: port,
                updated_at_epoch_ms: now_epoch_ms(),
                app_state: BTreeMap::new(),
                nodes: Vec::new(),
            }),
            operations: RwLock::new(Vec::new()),
            target_states: RwLock::new(HashMap::new()),
            next_operation_seq: RwLock::new(1),
            app_name,
        }
    }

    pub fn app_name(&self) -> &str {
        &self.app_name
    }

    pub fn console_title(&self) -> Option<&str> {
        self.console_title
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    }

    pub fn build_version(&self) -> i32 {
        *self.build_version.read()
    }

    pub fn set_build_version(&self, version: i32) {
        *self.build_version.write() = version.max(0);
    }

    pub fn snapshot(&self) -> DebugSnapshot {
        self.snapshot.read().clone()
    }

    pub fn operations(&self) -> Vec<DebugOperation> {
        self.operations.read().clone()
    }

    pub fn target_states(&self) -> HashMap<String, BTreeMap<String, String>> {
        self.target_states.read().clone()
    }

    pub fn update_snapshot(
        &self,
        screen_name: impl Into<String>,
        app_state: BTreeMap<String, String>,
        nodes: Vec<DebugNode>,
    ) {
        let mut snapshot = self.snapshot.write();
        *snapshot = DebugSnapshot {
            app_name: self.app_name.clone(),
            screen_name: screen_name.into(),
            component_count: nodes.len(),
            server_host: self.host.clone(),
            server_port: self.port,
            updated_at_epoch_ms: now_epoch_ms(),
            app_state,
            nodes: {
                let mut sorted = nodes;
                sorted.sort_by(|a, b| a.id.cmp(&b.id));
                sorted
            },
        };
    }

    pub fn record_operation(
        &self,
        source: OperationSource,
        action: impl Into<String>,
        target_id: Option<String>,
        text: Option<String>,
        dx: Option<f32>,
        dy: Option<f32>,
        success: Option<bool>,
        message: Option<String>,
        extra: BTreeMap<String, String>,
    ) -> DebugOperation {
        let snapshot = self.snapshot.read().clone();
        let target_node = target_id
            .as_ref()
            .and_then(|id| snapshot.nodes.iter().find(|node| &node.id == id));

        let mut next_seq = self.next_operation_seq.write();
        let operation = DebugOperation {
            seq: *next_seq,
            source,
            action: action.into(),
            target_id: target_id.clone(),
            target_parent_id: target_node.and_then(|node| node.parent_id.clone()),
            target_type: target_node.map(|node| node.node_type.clone()),
            target_text: target_node.and_then(|node| node.text.clone()),
            screen_name: snapshot.screen_name.clone(),
            text,
            dx,
            dy,
            success,
            message,
            extra,
            created_at_epoch_ms: now_epoch_ms(),
        };
        *next_seq += 1;

        let mut operations = self.operations.write();
        operations.push(operation.clone());
        if operations.len() > LOG_LIMIT {
            let drain = operations.len() - LOG_LIMIT;
            operations.drain(0..drain);
        }
        operation
    }

    pub fn clear_operations(&self) -> usize {
        let mut operations = self.operations.write();
        let count = operations.len();
        operations.clear();
        count
    }

    pub fn update_target_state(&self, target_id: impl Into<String>, state: BTreeMap<String, String>) {
        self.target_states
            .write()
            .insert(target_id.into(), state);
    }

    pub fn query_snapshot(&self, query: &DebugSnapshotQuery) -> DebugSnapshot {
        let snapshot = self.snapshot.read().clone();
        let nodes = filter_nodes(&snapshot.nodes, query);
        let app_state = if query.app_state_keys.is_empty() {
            snapshot.app_state.clone()
        } else {
            snapshot
                .app_state
                .iter()
                .filter(|(key, _)| query.app_state_keys.contains(*key))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect()
        };
        DebugSnapshot {
            component_count: nodes.len(),
            app_state,
            nodes,
            ..snapshot
        }
    }

    pub fn query_operations(&self, query: &DebugOperationsQuery) -> DebugOperationsResult {
        let mut operations = self.operations.read().clone();
        let filtered: Vec<_> = operations
            .iter()
            .filter(|operation| {
                query
                    .after_seq
                    .map(|after| operation.seq > after)
                    .unwrap_or(true)
            })
            .filter(|operation| {
                query.sources.is_empty() || query.sources.contains(&operation.source)
            })
            .cloned()
            .collect();

        let limit = query.limit;
        let items: Vec<_> = filtered.iter().take(limit).cloned().collect();
        if query.consume && !items.is_empty() {
            let consumed: HashSet<_> = items.iter().map(|item| item.seq).collect();
            operations.retain(|operation| !consumed.contains(&operation.seq));
            *self.operations.write() = operations;
        }

        DebugOperationsResult {
            next_after_seq: items.last().map(|item| item.seq).unwrap_or(query.after_seq.unwrap_or(0)),
            remaining_count: filtered.len().saturating_sub(items.len()),
            items,
        }
    }
}

fn filter_nodes(nodes: &[DebugNode], query: &DebugSnapshotQuery) -> Vec<DebugNode> {
    if nodes.is_empty() {
        return Vec::new();
    }

    let node_by_id: HashMap<_, _> = nodes.iter().map(|node| (node.id.clone(), node)).collect();
    let mut children_by_parent: HashMap<Option<String>, Vec<&DebugNode>> = HashMap::new();
    for node in nodes {
        children_by_parent
            .entry(node.parent_id.clone())
            .or_default()
            .push(node);
    }

    let filtered_base: Vec<_> = nodes
        .iter()
        .filter(|node| {
            (query.node_ids.is_empty() || query.node_ids.contains(&node.id))
                && (!query.visible_only || node.visible)
                && (!query.clickable_only || node.clickable)
                && (query.types.is_empty() || query.types.contains(&node.node_type))
                && matches_text_query(node, query.text_query.as_deref())
        })
        .collect();

    let mut expanded_ids = HashSet::new();
    for node in &filtered_base {
        expanded_ids.insert(node.id.clone());
        if query.include_ancestors {
            expanded_ids.extend(collect_ancestor_ids(node, &node_by_id, query.ancestor_depth));
        }
        if query.descendant_depth > 0 {
            expanded_ids.extend(collect_descendant_ids(
                &node.id,
                &children_by_parent,
                query.descendant_depth,
            ));
        }
    }

    let resolved: Vec<_> = if has_node_filter(query) {
        nodes
            .iter()
            .filter(|node| expanded_ids.contains(&node.id))
            .cloned()
            .collect()
    } else {
        nodes.to_vec()
    };

    if let Some(limit) = query.limit {
        resolved.into_iter().take(limit).collect()
    } else {
        resolved
    }
}

fn has_node_filter(query: &DebugSnapshotQuery) -> bool {
    !query.node_ids.is_empty()
        || query.include_ancestors
        || query.descendant_depth > 0
        || query.visible_only
        || query.clickable_only
        || !query.types.is_empty()
        || query.text_query.as_ref().is_some_and(|value| !value.is_empty())
        || query.limit.is_some()
}

fn collect_ancestor_ids(
    node: &DebugNode,
    node_by_id: &HashMap<String, &DebugNode>,
    ancestor_depth: Option<usize>,
) -> HashSet<String> {
    let mut result = HashSet::new();
    let mut current_parent_id = node.parent_id.clone();
    let mut depth = 0usize;
    while let Some(parent_id) = current_parent_id {
        let Some(parent) = node_by_id.get(&parent_id) else {
            break;
        };
        result.insert(parent.id.clone());
        current_parent_id = parent.parent_id.clone();
        depth += 1;
        if ancestor_depth.is_some_and(|limit| depth >= limit) {
            break;
        }
    }
    result
}

fn collect_descendant_ids(
    node_id: &str,
    children_by_parent: &HashMap<Option<String>, Vec<&DebugNode>>,
    descendant_depth: usize,
) -> HashSet<String> {
    let mut result = HashSet::new();
    let mut frontier = vec![node_id.to_string()];
    for _ in 0..descendant_depth {
        let mut next_frontier = Vec::new();
        for parent_id in frontier {
            for child in children_by_parent.get(&Some(parent_id)).into_iter().flatten() {
                if result.insert(child.id.clone()) {
                    next_frontier.push(child.id.clone());
                }
            }
        }
        if next_frontier.is_empty() {
            break;
        }
        frontier = next_frontier;
    }
    result
}

fn matches_text_query(node: &DebugNode, text_query: Option<&str>) -> bool {
    let Some(query) = text_query.filter(|value| !value.is_empty()) else {
        return true;
    };
    let query = query.to_lowercase();
    node.text
        .as_deref()
        .is_some_and(|text| text.to_lowercase().contains(&query))
        || node.id.to_lowercase().contains(&query)
        || node.node_type.to_lowercase().contains(&query)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::DebugBounds;

    fn sample_nodes() -> Vec<DebugNode> {
        vec![
            DebugNode {
                id: "root".into(),
                parent_id: None,
                node_type: "Column".into(),
                text: None,
                role: None,
                background_color: None,
                content_color: None,
                visible: true,
                enabled: true,
                clickable: false,
                value: None,
                extra: BTreeMap::new(),
                bounds: None,
            },
            DebugNode {
                id: "save_button".into(),
                parent_id: Some("root".into()),
                node_type: "Button".into(),
                text: Some("Save".into()),
                role: Some("button".into()),
                background_color: None,
                content_color: None,
                visible: true,
                enabled: true,
                clickable: true,
                value: None,
                extra: BTreeMap::new(),
                bounds: Some(DebugBounds {
                    left: 1.0,
                    top: 2.0,
                    width: 3.0,
                    height: 4.0,
                }),
            },
        ]
    }

    #[test]
    fn snapshot_subtree_filter() {
        let store = DebugBridgeStore::new("Demo", None, "127.0.0.1", 8787);
        store.update_snapshot("DemoScreen", BTreeMap::new(), sample_nodes());

        let query = DebugSnapshotQuery {
            node_ids: HashSet::from(["root".to_string()]),
            descendant_depth: 1,
            ..Default::default()
        };
        let snapshot = store.query_snapshot(&query);
        assert_eq!(snapshot.nodes.len(), 2);
    }

    #[test]
    fn logs_ring_buffer() {
        let store = DebugBridgeStore::new("Demo", None, "127.0.0.1", 8787);
        for index in 0..210 {
            store.record_operation(
                OperationSource::Human,
                format!("event_{index}"),
                None,
                None,
                None,
                None,
                Some(true),
                Some("ok".into()),
                BTreeMap::new(),
            );
        }
        assert_eq!(store.operations().len(), LOG_LIMIT);
    }
}
