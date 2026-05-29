use crate::models::DebugBounds;
use crate::registry::{DebugNodeDraft, DebugNodeRegistry};
use dioxus::prelude::*;

#[derive(Debug, Clone, PartialEq)]
pub struct DebugNodeSpec {
    pub id: String,
    pub parent_id: Option<String>,
    pub node_type: String,
    pub text: Option<String>,
    pub role: Option<String>,
    pub visible: bool,
    pub enabled: bool,
    pub clickable: bool,
    pub value: Option<String>,
    pub extra: std::collections::BTreeMap<String, String>,
}

impl DebugNodeSpec {
    pub fn new(id: impl Into<String>, node_type: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            parent_id: None,
            node_type: node_type.into(),
            text: None,
            role: None,
            visible: true,
            enabled: true,
            clickable: false,
            value: None,
            extra: std::collections::BTreeMap::new(),
        }
    }
}

// @rule opt-in 节点：display:contents 包裹，尽量不影响布局
#[component]
pub fn DebugNode(
    registry: DebugNodeRegistry,
    spec: DebugNodeSpec,
    children: Element,
) -> Element {
    let id = spec.id.clone();
    let draft = DebugNodeDraft {
        id: spec.id.clone(),
        parent_id: spec.parent_id.clone(),
        node_type: spec.node_type.clone(),
        text: spec.text.clone(),
        role: spec.role.clone(),
        background_color: None,
        content_color: None,
        visible: spec.visible,
        enabled: spec.enabled,
        clickable: spec.clickable,
        value: spec.value.clone(),
        extra: spec.extra.clone(),
        bounds: None,
    };

    use_effect({
        let registry = registry.clone();
        let draft = draft.clone();
        move || {
            registry.upsert(draft.clone());
        }
    });

    use_drop({
        let registry = registry.clone();
        let id = id.clone();
        move || {
            registry.remove(&id);
        }
    });

    let registry_for_mount = registry.clone();
    let node_id = spec.id.clone();

    rsx! {
        div {
            style: "display: contents;",
            onmounted: move |event| {
                let registry = registry_for_mount.clone();
                let node_id = node_id.clone();
                async move {
                    if let Ok(rect) = event.data().get_client_rect().await {
                        registry.update_bounds(
                            &node_id,
                            DebugBounds {
                                left: rect.origin.x as f32,
                                top: rect.origin.y as f32,
                                width: rect.size.width as f32,
                                height: rect.size.height as f32,
                            },
                        );
                    }
                }
            },
            {children}
        }
    }
}
