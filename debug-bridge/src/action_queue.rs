use crate::models::{ActionRequest, ActionResult};
use parking_lot::Mutex;
use std::collections::HashMap;
use tokio::sync::oneshot;

pub struct ActionQueue {
    inner: Mutex<ActionQueueInner>,
}

struct ActionQueueInner {
    next_id: u64,
    pending: HashMap<u64, PendingEntry>,
}

struct PendingEntry {
    request: ActionRequest,
    response_tx: oneshot::Sender<ActionResult>,
}

impl Default for ActionQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl ActionQueue {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(ActionQueueInner {
                next_id: 1,
                pending: HashMap::new(),
            }),
        }
    }

    pub fn enqueue(&self, request: ActionRequest) -> (u64, oneshot::Receiver<ActionResult>) {
        let (tx, rx) = oneshot::channel();
        let mut inner = self.inner.lock();
        let id = inner.next_id;
        inner.next_id += 1;
        inner.pending.insert(
            id,
            PendingEntry {
                request,
                response_tx: tx,
            },
        );
        (id, rx)
    }

    pub fn drain_for_local_dispatch(&self) -> Vec<(ActionRequest, oneshot::Sender<ActionResult>)> {
        let mut inner = self.inner.lock();
        inner
            .pending
            .drain()
            .map(|(_, entry)| (entry.request, entry.response_tx))
            .collect()
    }

    pub fn list_for_remote_dispatch(&self) -> Vec<(u64, ActionRequest)> {
        self.inner
            .lock()
            .pending
            .iter()
            .map(|(id, entry)| (*id, entry.request.clone()))
            .collect()
    }

    pub fn complete(&self, id: u64, result: ActionResult) -> bool {
        if let Some(entry) = self.inner.lock().pending.remove(&id) {
            entry.response_tx.send(result).is_ok()
        } else {
            false
        }
    }
}
