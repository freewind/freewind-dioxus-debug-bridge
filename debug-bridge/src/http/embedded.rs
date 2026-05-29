use crate::handler::DebugBridgeHandler;
use crate::http::routes::{build_router, HttpBridgeState, SharedBridgeRuntime};
use crate::models::ActionResult;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::oneshot;

pub struct EmbeddedHttpServer {
    host: String,
    port: u16,
    shutdown: tokio::sync::watch::Sender<bool>,
    join_handle: parking_lot::Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl EmbeddedHttpServer {
    pub fn start(
        host: impl Into<String>,
        port: u16,
        handler: Arc<DebugBridgeHandler>,
        runtime: Arc<SharedBridgeRuntime>,
    ) -> Self {
        let host = host.into();
        let (shutdown_tx, shutdown_rx) = tokio::sync::watch::channel(false);
        let addr: SocketAddr = format!("{host}:{port}")
            .parse()
            .expect("valid debug bridge bind address");

        let runtime_for_thread = runtime.clone();
        let handler_for_thread = handler.clone();
        let join_handle = std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("debug bridge tokio runtime");
            rt.block_on(async move {
                let router = build_router(HttpBridgeState {
                    handler: handler_for_thread,
                    runtime: runtime_for_thread,
                });

                let listener = tokio::net::TcpListener::bind(addr)
                    .await
                    .expect("bind debug bridge port");
                let mut shutdown_rx = shutdown_rx;
                axum::serve(listener, router)
                    .with_graceful_shutdown(async move {
                        let _ = shutdown_rx.changed().await;
                    })
                    .await
                    .expect("debug bridge server");
            });
        });

        Self {
            host,
            port,
            shutdown: shutdown_tx,
            join_handle: parking_lot::Mutex::new(Some(join_handle)),
        }
    }

    pub fn stop(&self) {
        let _ = self.shutdown.send(true);
        if let Some(handle) = self.join_handle.lock().take() {
            let _ = handle.join();
        }
    }

    pub fn base_url(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }
}

pub fn complete_action_response(
    sender: oneshot::Sender<ActionResult>,
    result: ActionResult,
) {
    let _ = sender.send(result);
}
