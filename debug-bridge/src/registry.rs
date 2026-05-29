use crate::models::{DebugBounds, DebugNode};
use parking_lot::RwLock;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Debug, Clone, Default)]
pub struct DebugNodeDraft {
    pub id: String,
    pub parent_id: Option<String>,
    pub node_type: String,
    pub text: Option<String>,
    pub role: Option<String>,
    pub background_color: Option<String>,
    pub content_color: Option<String>,
    pub visible: bool,
    pub enabled: bool,
    pub clickable: bool,
    pub value: Option<String>,
    pub extra: BTreeMap<String, String>,
    pub bounds: Option<DebugBounds>,
}

#[derive(Clone)]
pub struct DebugNodeRegistry {
    inner: Arc<RwLock<RegistryInner>>,
}

impl Default for DebugNodeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl PartialEq for DebugNodeRegistry {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

#[derive(Default)]
struct RegistryInner {
    nodes: BTreeMap<String, DebugNodeDraft>,
    version: u32,
}

impl DebugNodeRegistry {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(RwLock::new(RegistryInner::default())),
        }
    }

    pub fn version(&self) -> u32 {
        self.inner.read().version
    }

    pub fn upsert(&self, draft: DebugNodeDraft) {
        let mut inner = self.inner.write();
        inner.nodes.insert(draft.id.clone(), draft);
        inner.version = inner.version.wrapping_add(1);
    }

    pub fn update_bounds(&self, id: &str, bounds: DebugBounds) {
        let mut inner = self.inner.write();
        if let Some(node) = inner.nodes.get_mut(id) {
            node.bounds = Some(bounds);
            inner.version = inner.version.wrapping_add(1);
        }
    }

    pub fn remove(&self, id: &str) {
        let mut inner = self.inner.write();
        if inner.nodes.remove(id).is_some() {
            inner.version = inner.version.wrapping_add(1);
        }
    }

    pub fn snapshot_nodes(&self) -> Vec<DebugNode> {
        self.inner
            .read()
            .nodes
            .values()
            .map(|draft| DebugNode {
                id: draft.id.clone(),
                parent_id: draft.parent_id.clone(),
                node_type: draft.node_type.clone(),
                text: draft.text.clone(),
                role: draft.role.clone(),
                background_color: draft.background_color.clone(),
                content_color: draft.content_color.clone(),
                visible: draft.visible,
                enabled: draft.enabled,
                clickable: draft.clickable,
                value: draft.value.clone(),
                extra: draft.extra.clone(),
                bounds: draft.bounds.clone(),
            })
            .collect()
    }
}
