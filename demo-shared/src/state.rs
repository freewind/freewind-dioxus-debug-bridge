use parking_lot::Mutex;
use std::sync::Arc;

#[derive(Clone)]
pub struct DemoState {
    inner: Arc<Mutex<DemoStateInner>>,
}

impl PartialEq for DemoState {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

impl Default for DemoState {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(DemoStateInner::default())),
        }
    }
}

#[derive(Default)]
struct DemoStateInner {
    pub keyword: String,
    pub enabled: bool,
    pub save_count: u32,
    pub status: String,
}

impl DemoState {
    pub fn keyword(&self) -> String {
        self.inner.lock().keyword.clone()
    }

    pub fn enabled(&self) -> bool {
        self.inner.lock().enabled
    }

    pub fn save_count(&self) -> u32 {
        self.inner.lock().save_count
    }

    pub fn status(&self) -> String {
        self.inner.lock().status.clone()
    }

    pub fn set_keyword(&self, keyword: String) {
        self.inner.lock().keyword = keyword;
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.inner.lock().enabled = enabled;
    }

    pub fn on_save(&self) -> bool {
        let mut inner = self.inner.lock();
        if !inner.enabled {
            inner.status = "save blocked: disabled".into();
            return false;
        }
        inner.save_count += 1;
        inner.status = format!("saved keyword={}", inner.keyword);
        true
    }

    pub fn reset(&self) {
        let mut inner = self.inner.lock();
        inner.keyword.clear();
        inner.enabled = true;
        inner.save_count = 0;
        inner.status = "reset".into();
    }
}
