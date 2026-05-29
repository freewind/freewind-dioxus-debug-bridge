use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

// @rule 协议字段对齐 freewind-debug-bridge-web/src/api-spec.ts

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugBounds {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugNode {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(rename = "type")]
    pub node_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_color: Option<String>,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub clickable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty", default)]
    pub extra: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<DebugBounds>,
}

fn default_true() -> bool {
    true
}

impl DebugNode {
    pub fn new(id: impl Into<String>, node_type: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            parent_id: None,
            node_type: node_type.into(),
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
        }
    }

    pub fn wire_type(&self) -> &str {
        &self.node_type
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DebugSnapshot {
    pub app_name: String,
    pub screen_name: String,
    pub component_count: usize,
    pub server_host: String,
    pub server_port: u16,
    pub updated_at_epoch_ms: i64,
    pub app_state: BTreeMap<String, String>,
    pub nodes: Vec<DebugNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugActionSpec {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugActionTarget {
    pub target_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screen: Option<String>,
    #[serde(default)]
    pub actions: Vec<DebugActionSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionRequest {
    pub action: String,
    pub target_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dx: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dy: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<BTreeMap<String, String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionResult {
    pub ok: bool,
    pub message: String,
    pub error_type: Option<String>,
    pub duration_ms: Option<u64>,
    pub timed_out: bool,
}

impl ActionResult {
    pub fn ok(message: impl Into<String>) -> Self {
        Self {
            ok: true,
            message: message.into(),
            error_type: None,
            duration_ms: None,
            timed_out: false,
        }
    }

    pub fn fail(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            message: message.into(),
            error_type: None,
            duration_ms: None,
            timed_out: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationSource {
    System,
    Human,
    Ai,
}

impl OperationSource {
    pub fn wire_value(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Human => "human",
            Self::Ai => "ai",
        }
    }

    pub fn from_wire(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "human" => Some(Self::Human),
            "ai" => Some(Self::Ai),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DebugOperation {
    pub seq: u64,
    pub source: OperationSource,
    pub action: String,
    pub target_id: Option<String>,
    pub target_parent_id: Option<String>,
    pub target_type: Option<String>,
    pub target_text: Option<String>,
    pub screen_name: String,
    pub text: Option<String>,
    pub dx: Option<f32>,
    pub dy: Option<f32>,
    pub success: Option<bool>,
    pub message: Option<String>,
    pub extra: BTreeMap<String, String>,
    pub created_at_epoch_ms: i64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DebugSnapshotQuery {
    pub node_fields: HashSet<String>,
    pub app_state_keys: HashSet<String>,
    pub node_ids: HashSet<String>,
    pub include_ancestors: bool,
    pub ancestor_depth: Option<usize>,
    pub descendant_depth: usize,
    pub visible_only: bool,
    pub clickable_only: bool,
    pub types: HashSet<String>,
    pub text_query: Option<String>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DebugOperationsQuery {
    pub after_seq: Option<u64>,
    pub limit: usize,
    pub consume: bool,
    pub sources: HashSet<OperationSource>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DebugOperationsResult {
    pub items: Vec<DebugOperation>,
    pub next_after_seq: u64,
    pub remaining_count: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LogsQueryParams {
    pub event: Option<String>,
    pub level: Option<String>,
    pub source: Option<String>,
    pub target_id: Option<String>,
    pub screen: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub keyword: Option<String>,
    pub after_seq: Option<u64>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StateQueryParams {
    pub keys: HashSet<String>,
    pub target_id: Option<String>,
    pub scope: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActionCatalogQuery {
    pub target_id: Option<String>,
    pub action: Option<String>,
    pub screen: Option<String>,
}

pub const COMPACT_NODE_FIELDS: &[&str] = &[
    "id", "parentId", "type", "text", "role", "visible", "enabled", "clickable", "value", "bounds",
];

pub const ALL_NODE_FIELDS: &[&str] = &[
    "id",
    "parentId",
    "type",
    "text",
    "role",
    "backgroundColor",
    "contentColor",
    "visible",
    "enabled",
    "clickable",
    "value",
    "extra",
    "bounds",
];

pub fn node_action_key(id: &str, action: &str) -> String {
    format!("{id}::{action}")
}

pub fn operation_level(operation: &DebugOperation) -> String {
    operation
        .extra
        .get("level")
        .cloned()
        .unwrap_or_else(|| {
            if operation.success == Some(false) {
                "warn".to_string()
            } else {
                "info".to_string()
            }
        })
}

pub fn operation_matches_keyword(operation: &DebugOperation, keyword: &str) -> bool {
    let haystack = format!(
        "{} {} {} {} {} {}",
        operation.action,
        operation.target_id.as_deref().unwrap_or(""),
        operation.target_text.as_deref().unwrap_or(""),
        operation.message.as_deref().unwrap_or(""),
        operation.text.as_deref().unwrap_or(""),
        operation
            .extra
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    haystack.to_lowercase().contains(&keyword.to_lowercase())
}
