//! Targeted binary delivery for live document subscriptions.

use std::sync::{mpsc, Arc};

use super::{lock, ConnId, PlanHub, BINARY_QUEUE_DEPTH};

impl PlanHub {
    pub fn register_binary(&self, id: ConnId) -> mpsc::Receiver<Arc<[u8]>> {
        let (tx, rx) = mpsc::sync_channel(BINARY_QUEUE_DEPTH);
        if let Some(entry) = lock(&self.conns).get(&id) {
            let _ = entry.binary.set(tx);
        }
        rx
    }

    pub fn send_binary_to_conns(&self, ids: &[ConnId], frame: Arc<[u8]>) {
        let mut conns = lock(&self.conns);
        for id in ids {
            let Some(entry) = conns.get(id) else { continue };
            let Some(tx) = entry.binary.get() else {
                continue;
            };
            if tx.try_send(Arc::clone(&frame)).is_err() {
                lock(&entry.tx).take();
                conns.remove(id);
            }
        }
    }
}
