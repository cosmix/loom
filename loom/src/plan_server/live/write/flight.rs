use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Instant;

use super::lock;

#[derive(Default)]
pub(super) struct Flights {
    active: Mutex<HashSet<PathBuf>>,
    changed: Condvar,
}

pub(super) struct Flight {
    flights: Arc<Flights>,
    path: PathBuf,
}

impl Flights {
    pub(super) fn acquire(self: &Arc<Self>, path: &Path, deadline: Instant) -> Option<Flight> {
        let (mut active, _) = self
            .changed
            .wait_timeout_while(
                lock(&self.active),
                deadline.saturating_duration_since(Instant::now()),
                |active| active.contains(path),
            )
            .unwrap_or_else(PoisonError::into_inner);
        if !active.insert(path.into()) {
            return None;
        }
        Some(Flight {
            flights: self.clone(),
            path: path.into(),
        })
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        lock(&self.flights.active).remove(&self.path);
        self.flights.changed.notify_all();
    }
}
