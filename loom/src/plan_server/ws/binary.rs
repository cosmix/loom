//! Reliable document frames, best-effort pointers, and the latest presenter view.

use std::sync::{mpsc, Arc, Mutex, Weak};

use super::{lock, ConnId, PlanHub, BINARY_QUEUE_DEPTH};
use crate::plan_server::live::frame::{self, Kind};

const POINTER_QUEUE_DEPTH: usize = 32;

pub(in crate::plan_server) struct PointerFrame {
    pub bytes: Arc<[u8]>,
    anchors: Weak<()>,
}

impl PointerFrame {
    pub fn current(&self) -> bool {
        self.anchors.strong_count() > 0
    }
}

pub(super) type ViewSlot = Arc<Mutex<Option<Arc<[u8]>>>>;

pub(in crate::plan_server) struct PresenceInbox {
    pub pointers: mpsc::Receiver<PointerFrame>,
    view: ViewSlot,
}

impl PresenceInbox {
    pub fn take_view(&self) -> Option<Arc<[u8]>> {
        lock(&self.view).take()
    }
}

impl PlanHub {
    pub(in crate::plan_server) fn register_presence(&self, id: ConnId) -> PresenceInbox {
        let (tx, pointers) = mpsc::sync_channel(POINTER_QUEUE_DEPTH);
        let view = lock(&self.conns)
            .get(&id)
            .map(|entry| {
                let _ = entry.pointers.set(tx);
                entry.view.clone()
            })
            .unwrap_or_default();
        PresenceInbox { pointers, view }
    }

    // Pending pointers may still carry an earlier meaning for a recycled anchor id.
    pub(in crate::plan_server) fn anchors_changed(&self, id: ConnId) {
        if let Some(entry) = lock(&self.conns).get(&id) {
            *lock(&entry.anchors) = Arc::default();
        }
    }

    pub fn register_binary(&self, id: ConnId) -> mpsc::Receiver<Arc<[u8]>> {
        let (tx, rx) = mpsc::sync_channel(BINARY_QUEUE_DEPTH);
        if let Some(entry) = lock(&self.conns).get(&id) {
            let _ = entry.binary.set(tx);
        }
        rx
    }

    pub fn send_binary_to_conns(&self, ids: &[ConnId], frame: Arc<[u8]>) {
        if let Some((kind @ (Kind::Pointer | Kind::View), _, _)) = frame::decode(&frame) {
            let conns = lock(&self.conns);
            for entry in ids.iter().filter_map(|id| conns.get(id)) {
                if kind == Kind::View {
                    *lock(&entry.view) = Some(frame.clone());
                } else if let Some(tx) = entry.pointers.get() {
                    let _ = tx.try_send(PointerFrame {
                        bytes: frame.clone(),
                        anchors: Arc::downgrade(&lock(&entry.anchors)),
                    });
                }
            }
            return;
        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::ids::{BrowserId, ConnCtx, PublicId};
    #[test]
    fn test_presence_overflow_preserves_document_delivery() {
        let hub = PlanHub::new();
        let browser = BrowserId::mint().unwrap();
        let conn = ConnCtx {
            browser: browser.clone(),
            id: ConnId(1),
            public_id: PublicId::mint(),
            person: None,
            sign_out_url: None,
        };
        let _text = hub.register(&conn);
        let docs = hub.register_binary(conn.id);
        let presence = hub.register_presence(conn.id);
        for i in 0..=BINARY_QUEUE_DEPTH {
            hub.send_binary_to_conns(&[conn.id], Arc::from([2 + (i % 2) as u8, 0, 0, 0]));
        }
        let doc = Arc::from([0, 1, 0, 7]);
        hub.send_binary_to_conns(&[conn.id], Arc::clone(&doc));
        assert_eq!(hub.connections_of(&browser), 1);
        assert_eq!(docs.try_recv().unwrap(), doc);
        assert_eq!(presence.pointers.try_iter().count(), POINTER_QUEUE_DEPTH);
    }
}
