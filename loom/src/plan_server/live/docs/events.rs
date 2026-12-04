use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, PoisonError};

pub use super::LiveEvent;

type Listener = dyn Fn(&LiveEvent) + Send + Sync;

#[derive(Default)]
pub struct LiveEvents {
    listeners: Mutex<Vec<Arc<Listener>>>,
}

impl LiveEvents {
    pub fn subscribe(&self, listener: Box<Listener>) {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(listener.into());
    }

    pub fn emit(&self, event: LiveEvent) {
        let listeners = self
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        for listener in listeners {
            if catch_unwind(AssertUnwindSafe(|| listener(&event))).is_err() {
                tracing::warn!("live document event subscriber panicked");
            }
        }
    }
}
