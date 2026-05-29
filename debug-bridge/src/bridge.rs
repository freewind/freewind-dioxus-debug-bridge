use crate::action_bus::{ActionBus, ActionHandler};
use crate::handler::DebugBridgeHandler;
use crate::models::{ActionRequest, ActionResult, DebugNode};
#[cfg(feature = "embedded-server")]
use crate::http::embedded::EmbeddedHttpServer;
#[cfg(feature = "embedded-server")]
use crate::http::routes::SharedBridgeRuntime;
#[cfg(feature = "embedded-server")]
use parking_lot::Mutex;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

pub struct DebugBridge {
    store: Arc<crate::store::DebugBridgeStore>,
    handler: Arc<DebugBridgeHandler>,
    action_bus: Arc<ActionBus>,
    #[cfg(feature = "embedded-server")]
    runtime: Arc<SharedBridgeRuntime>,
    #[cfg(feature = "embedded-server")]
    server: Mutex<Option<EmbeddedHttpServer>>,
    host: String,
    port: u16,
}

impl DebugBridge {
    pub fn new(app_name: impl Into<String>, host: impl Into<String>, port: u16) -> Self {
        Self::with_console_title(app_name, None, host, port)
    }

    pub fn with_console_title(
        app_name: impl Into<String>,
        console_title: Option<String>,
        host: impl Into<String>,
        port: u16,
    ) -> Self {
        let host = host.into();
        let store = Arc::new(crate::store::DebugBridgeStore::new(
            app_name,
            console_title,
            host.clone(),
            port,
        ));
        let action_bus = Arc::new(ActionBus::new());
        let handler = Arc::new(DebugBridgeHandler::new(store.clone(), action_bus.clone()));
        Self {
            store,
            handler: handler.clone(),
            action_bus,
            #[cfg(feature = "embedded-server")]
            runtime: Arc::new(SharedBridgeRuntime::new(handler)),
            #[cfg(feature = "embedded-server")]
            server: Mutex::new(None),
            host,
            port,
        }
    }

    pub fn handler(&self) -> Arc<DebugBridgeHandler> {
        self.handler.clone()
    }

    #[cfg(feature = "embedded-server")]
    pub fn runtime(&self) -> Arc<SharedBridgeRuntime> {
        self.runtime.clone()
    }

    pub fn set_build_version(&self, version: i32) {
        self.store.set_build_version(version);
    }

    #[cfg(feature = "embedded-server")]
    pub fn start(&self) {
        if self.server.lock().is_some() {
            return;
        }
        let server = EmbeddedHttpServer::start(
            self.host.clone(),
            self.port,
            self.handler.clone(),
            self.runtime.clone(),
        );
        *self.server.lock() = Some(server);
    }

    #[cfg(feature = "embedded-server")]
    pub fn stop(&self) {
        if let Some(server) = self.server.lock().take() {
            server.stop();
        }
    }

    #[cfg(feature = "embedded-server")]
    pub fn base_url(&self) -> String {
        self.server
            .lock()
            .as_ref()
            .map(|server| server.base_url())
            .unwrap_or_else(|| format!("http://{}:{}", self.host, self.port))
    }

    pub fn publish_snapshot(
        &self,
        screen_name: impl Into<String>,
        app_state: BTreeMap<String, String>,
        nodes: Vec<DebugNode>,
    ) {
        self.handler
            .publish_snapshot(screen_name, app_state, nodes);
    }

    pub fn publish_target_state(&self, target_id: impl Into<String>, state: BTreeMap<String, String>) {
        self.store.update_target_state(target_id, state);
    }

    pub fn log(
        &self,
        event: impl Into<String>,
        target_id: Option<&str>,
        summary: Option<String>,
        data: BTreeMap<String, String>,
    ) {
        let mut extra = data;
        if let Some(summary) = summary {
            extra.insert("summary".into(), summary);
        }
        self.handler.record_human_operation(
            event,
            target_id.map(str::to_string),
            None,
            None,
            None,
            Some(true),
            None,
            extra,
        );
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
        self.action_bus.register_node_action(
            id,
            action,
            args,
            summary,
            target_type,
            screen,
            handler,
        );
    }

    pub fn register_intent(
        &self,
        name: &str,
        args: Vec<String>,
        summary: Option<String>,
        handler: ActionHandler,
    ) {
        self.action_bus
            .register_intent(name, args, summary, handler);
    }

    pub fn perform_action_on_main_thread(&self, request: ActionRequest) -> ActionResult {
        self.handler.dispatch_action(&request)
    }

    #[cfg(feature = "embedded-server")]
    pub fn process_pending_actions(&self) {
        let pending = self.runtime.drain_pending();
        for (request, sender) in pending {
            let result = self.handler.perform_action(
                request.clone(),
                Duration::from_millis(3_000),
                |req| self.handler.dispatch_action(&req),
            );
            crate::http::embedded::complete_action_response(sender, result);
        }
    }
}

impl PartialEq for DebugBridge {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.store, &other.store)
    }
}
