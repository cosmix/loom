use std::cell::Cell;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Condvar;

use super::*;

thread_local! { static IN_LISTENER: Cell<bool> = const { Cell::new(false) }; }

pub type SubId = u64;
type Listener = dyn Fn(&EditBatch) + Send + Sync;

#[derive(Default)]
pub(super) struct Listeners {
    next_id: AtomicU64,
    callbacks: Mutex<BTreeMap<SubId, Arc<Listener>>>,
}

#[derive(Default)]
pub(super) struct PathSlot {
    pub(super) reservation: Mutex<()>,
    disk: Mutex<()>,
    sequence: AtomicU64,
    gate: Mutex<Gate>,
    advanced: Condvar,
}

#[derive(Default)]
struct Gate {
    delivered: u64,
    running: bool,
    queued: BTreeMap<u64, EditBatch>,
}

impl LiveDocs {
    /// Serialises a document's file I/O between the writer (take, read, replace,
    /// `finish_write`) and the disk merger (read, merge), so a stale read is never
    /// merged after a write. Take it before any registry or entry lock. It is not reentrant.
    pub fn with_disk_lock<T>(&self, path: &Path, f: impl FnOnce() -> T) -> T {
        let slot = self.path_slot(path);
        let _disk = lock(&slot.disk);
        f()
    }

    pub(super) fn path_slot(&self, path: &Path) -> Arc<PathSlot> {
        lock(&self.slots).entry(path.into()).or_default().clone()
    }

    pub(super) fn next_edit_seq(&self, path: &Path) -> u64 {
        self.path_slot(path)
            .sequence
            .fetch_add(1, Ordering::Relaxed)
            + 1
    }

    pub fn subscribe_edits(&self, f: Box<Listener>) -> SubId {
        let id = self.listeners.next_id.fetch_add(1, Ordering::Relaxed);
        lock(&self.listeners.callbacks).insert(id, f.into());
        id
    }

    pub fn unsubscribe(&self, id: SubId) {
        lock(&self.listeners.callbacks).remove(&id);
    }

    pub(super) fn deliver(&self, batch: &EditBatch) {
        let slot = self.path_slot(&batch.path);
        let mut gate = lock(&slot.gate);
        let waiting = |gate: &mut Gate| gate.running || gate.delivered + 1 != batch.seq;
        if IN_LISTENER.get() && waiting(&mut gate) {
            // A callback must be able to edit this or another path without
            // waiting for its own return. The predecessor drains this batch.
            gate.queued.insert(batch.seq, batch.clone());
            return;
        }
        let mut gate = slot
            .advanced
            .wait_while(gate, waiting)
            .unwrap_or_else(PoisonError::into_inner);
        gate.running = true;
        drop(gate);
        self.call_listeners(batch);
        let mut delivered = batch.seq;
        loop {
            let mut gate = lock(&slot.gate);
            gate.delivered = delivered;
            let Some(next) = gate.queued.remove(&(delivered + 1)) else {
                gate.running = false;
                slot.advanced.notify_all();
                return;
            };
            drop(gate);
            self.call_listeners(&next);
            delivered = next.seq;
        }
    }

    fn call_listeners(&self, batch: &EditBatch) {
        let callbacks: Vec<_> = lock(&self.listeners.callbacks).values().cloned().collect();
        let nested = IN_LISTENER.replace(true);
        for callback in callbacks {
            if catch_unwind(AssertUnwindSafe(|| callback(batch))).is_err() {
                tracing::warn!("live edit subscriber panicked");
            }
        }
        IN_LISTENER.set(nested);
    }

    pub(super) fn edited(&self, path: &Path) {
        let writer = self
            .writer
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(writer) = writer {
            writer.edited(path);
        }
    }
}
