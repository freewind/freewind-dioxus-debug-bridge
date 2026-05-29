use super::node::DebugNodeSpec;

pub fn debug_button_spec(
    id: impl Into<String>,
    text: impl Into<String>,
    parent_id: Option<String>,
    enabled: bool,
) -> DebugNodeSpec {
    let text = text.into();
    DebugNodeSpec {
        id: id.into(),
        parent_id,
        node_type: "Button".into(),
        text: Some(text.clone()),
        role: Some("button".into()),
        visible: true,
        enabled,
        clickable: true,
        value: None,
        extra: [("label".into(), text)].into(),
    }
}

pub fn debug_text_field_spec(
    id: impl Into<String>,
    value: impl Into<String>,
    parent_id: Option<String>,
    label: Option<String>,
    enabled: bool,
) -> DebugNodeSpec {
    let value = value.into();
    let mut extra = std::collections::BTreeMap::new();
    extra.insert("length".into(), value.len().to_string());
    if let Some(label) = label.clone() {
        extra.insert("label".into(), label);
    }
    DebugNodeSpec {
        id: id.into(),
        parent_id,
        node_type: "TextField".into(),
        text: Some(label.unwrap_or_else(|| value.clone())),
        role: Some("input".into()),
        visible: true,
        enabled,
        clickable: true,
        value: Some(value),
        extra,
    }
}

pub fn debug_column_spec(id: impl Into<String>, parent_id: Option<String>) -> DebugNodeSpec {
    let mut spec = DebugNodeSpec::new(id, "Column");
    spec.parent_id = parent_id;
    spec
}

pub fn debug_switch_spec(
    id: impl Into<String>,
    checked: bool,
    parent_id: Option<String>,
    label: Option<String>,
    enabled: bool,
) -> DebugNodeSpec {
    let mut extra = std::collections::BTreeMap::new();
    extra.insert("checked".into(), checked.to_string());
    if let Some(label) = label.clone() {
        extra.insert("label".into(), label.clone());
    }
    DebugNodeSpec {
        id: id.into(),
        parent_id,
        node_type: "Switch".into(),
        text: label,
        role: Some("switch".into()),
        visible: true,
        enabled,
        clickable: true,
        value: Some(checked.to_string()),
        extra,
    }
}

pub fn debug_text_spec(id: impl Into<String>, text: impl Into<String>, parent_id: Option<String>) -> DebugNodeSpec {
    DebugNodeSpec {
        id: id.into(),
        parent_id,
        node_type: "Text".into(),
        text: Some(text.into()),
        role: Some("text".into()),
        visible: true,
        enabled: true,
        clickable: false,
        value: None,
        extra: std::collections::BTreeMap::new(),
    }
}