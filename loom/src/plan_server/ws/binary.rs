//! Reliable document frames, best-effort pointers, and the latest presenter view.

use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex, Weak};

use super::{lock, ConnId, PlanHub, BINARY_QUEUE_DEPTH};
use crate::plan_server::live::frame::{
    self, Kind, POINTER_GONE, POINTER_MOUSE_TAGS, POINTER_SELECTION_TAGS,
};

const POINTER_QUEUE_DEPTH: usize = 32;

/// What a pointer frame replaces: a sender's mouse and "gone" samples replace each other, its
/// selections replace each other, and a gone sample withdraws its queued selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Class {
    Pointer,
    Selection,
}

type Key = (u16, Class);

/// The anchor ids a frame was relayed under; `None` for a gone frame, which names no anchor
/// and so is current under any anchors.
type Anchors = Option<Weak<()>>;

pub(in crate::plan_server) struct PointerFrame {
    pub bytes: Arc<[u8]>,
    anchors: Anchors,
    // The key and the token of the `Latest` entry this queued frame delivers.
    key: Option<(Key, u64)>,
}

impl PointerFrame {
    pub fn current(&self) -> bool {
        self.anchors
            .as_ref()
            .is_none_or(|anchors| anchors.strong_count() > 0)
    }
}

struct Latest {
    bytes: Arc<[u8]>,
    anchors: Anchors,
    token: u64,
}

/// The newest frame for each key that has a queued frame; the queued frame carrying the same
/// token delivers it. A queued frame whose token no longer matches was withdrawn.
#[derive(Default)]
struct Table {
    latest: HashMap<Key, Latest>,
    next: u64,
}

/// A connection's presence state shared by the hub and its socket loop.
#[derive(Default)]
pub(super) struct Slots {
    view: Mutex<Option<Arc<[u8]>>>,
    table: Mutex<Table>,
}

pub(super) type ViewSlot = Arc<Slots>;

/// Queued pointer frames. A newer frame of the same sender and class replaces a queued one in
/// place, so a slow reader gets each sender's newest position, never a stale one.
pub(in crate::plan_server) struct PointerQueue {
    rx: mpsc::Receiver<PointerFrame>,
    slots: ViewSlot,
}

impl PointerQueue {
    #[cfg(test)]
    pub fn try_recv(&self) -> Result<PointerFrame, mpsc::TryRecvError> {
        loop {
            if let Some(frame) = self.newest(self.rx.try_recv()?) {
                return Ok(frame);
            }
        }
    }

    pub fn try_iter(&self) -> impl Iterator<Item = PointerFrame> + '_ {
        self.rx.try_iter().filter_map(|frame| self.newest(frame))
    }

    /// The newest frame of the queued frame's key, or `None` when it was withdrawn.
    fn newest(&self, mut frame: PointerFrame) -> Option<PointerFrame> {
        let Some((key, token)) = frame.key else {
            return Some(frame);
        };
        let mut table = lock(&self.slots.table);
        if table.latest.get(&key)?.token != token {
            return None;
        }
        let latest = table.latest.remove(&key)?;
        frame.bytes = latest.bytes;
        frame.anchors = latest.anchors;
        Some(frame)
    }
}

pub(in crate::plan_server) struct PresenceInbox {
    pub pointers: PointerQueue,
    view: ViewSlot,
}

impl PresenceInbox {
    pub fn take_view(&self) -> Option<Arc<[u8]>> {
        lock(&self.view.view).take()
    }
}

impl PlanHub {
    pub(in crate::plan_server) fn register_presence(&self, id: ConnId) -> PresenceInbox {
        let (tx, rx) = mpsc::sync_channel(POINTER_QUEUE_DEPTH);
        let view = lock(&self.conns)
            .get(&id)
            .map(|entry| {
                let _ = entry.pointers.set(tx);
                entry.view.clone()
            })
            .unwrap_or_default();
        PresenceInbox {
            pointers: PointerQueue {
                rx,
                slots: view.clone(),
            },
            view,
        }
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
        if let Some((kind @ (Kind::Pointer | Kind::View), _, payload)) = frame::decode(&frame) {
            let key = (kind == Kind::Pointer)
                .then(|| pointer_key(payload))
                .flatten();
            let conns = lock(&self.conns);
            for entry in ids.iter().filter_map(|id| conns.get(id)) {
                if kind == Kind::View {
                    *lock(&entry.view.view) = Some(frame.clone());
                } else {
                    queue_pointer(entry, &frame, key);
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

fn queue_pointer(entry: &super::Entry, frame: &Arc<[u8]>, key: Option<(Key, bool)>) {
    let Some(tx) = entry.pointers.get() else {
        return;
    };
    let gone = key.is_some_and(|(_, gone)| gone);
    let anchors = (!gone).then(|| Arc::downgrade(&lock(&entry.anchors)));
    let Some(((slot, class), _)) = key else {
        let _ = tx.try_send(PointerFrame {
            bytes: frame.clone(),
            anchors,
            key: None,
        });
        return;
    };
    // Hold the table across the send so the reader cannot take the frame before its entry.
    let mut table = lock(&entry.view.table);
    if gone {
        // The client clears the sender's selection on gone: a selection queued before the gone
        // must not be delivered after it.
        table.latest.remove(&(slot, Class::Selection));
    }
    let key = (slot, class);
    if let Some(queued) = table.latest.get_mut(&key) {
        queued.bytes = frame.clone();
        queued.anchors = anchors;
        return;
    }
    let token = table.next;
    table.next += 1;
    let latest = Latest {
        bytes: frame.clone(),
        anchors: anchors.clone(),
        token,
    };
    table.latest.insert(key, latest);
    let queued = PointerFrame {
        bytes: frame.clone(),
        anchors,
        key: Some((key, token)),
    };
    if tx.try_send(queued).is_err() {
        // Full or closed: nothing will deliver the entry.
        table.latest.remove(&key);
    }
}

/// The sender slot and class of a stamped pointer payload (`[slot u16 LE] ++ sample`), and
/// whether it is a gone sample.
fn pointer_key(stamped: &[u8]) -> Option<(Key, bool)> {
    let [lo, hi, sample @ ..] = stamped else {
        return None;
    };
    let slot = u16::from_le_bytes([*lo, *hi]);
    if sample == [POINTER_GONE] {
        return Some(((slot, Class::Pointer), true));
    }
    // The registry relays validated samples only, so the tag alone names the class.
    match sample.first()? {
        tag if POINTER_MOUSE_TAGS.contains(tag) => Some(((slot, Class::Pointer), false)),
        tag if POINTER_SELECTION_TAGS.contains(tag) => Some(((slot, Class::Selection), false)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::ids::{BrowserId, ConnCtx, PublicId};

    fn open(hub: &PlanHub) -> (ConnId, BrowserId) {
        let browser = BrowserId::mint().unwrap();
        let conn = ConnCtx {
            browser: browser.clone(),
            id: ConnId(1),
            public_id: PublicId::mint(),
            person: None,
            sign_out_url: None,
        };
        let _text = hub.register(&conn);
        (conn.id, browser)
    }

    fn pointer(slot: u16, sample: &[u8]) -> Arc<[u8]> {
        let stamped = [&slot.to_le_bytes()[..], sample].concat();
        frame::encode(Kind::Pointer, 0, &stamped).into()
    }

    #[test]
    fn test_presence_overflow_preserves_document_delivery() {
        let hub = PlanHub::new();
        let (conn, browser) = open(&hub);
        let docs = hub.register_binary(conn);
        let presence = hub.register_presence(conn);
        for i in 0..=BINARY_QUEUE_DEPTH {
            hub.send_binary_to_conns(&[conn], Arc::from([2 + (i % 2) as u8, 0, 0, 0]));
        }
        let doc = Arc::from([0, 1, 0, 7]);
        hub.send_binary_to_conns(&[conn], Arc::clone(&doc));
        assert_eq!(hub.connections_of(&browser), 1);
        assert_eq!(docs.try_recv().unwrap(), doc);
        assert_eq!(presence.pointers.try_iter().count(), POINTER_QUEUE_DEPTH);
    }

    #[test]
    fn test_newer_pointer_replaces_queued_one_per_sender_and_class() {
        let hub = PlanHub::new();
        let (conn, _) = open(&hub);
        let presence = hub.register_presence(conn);
        let sent = [
            pointer(1, &[0, 5, 0, 7, 0, 0, 0, 0]),
            pointer(2, &[0, 5, 0, 1, 0, 0, 0, 0]),
            pointer(1, &[0x10, 5, 0, 2, 9]),
            pointer(1, &[0, 5, 0, 8, 0, 0, 0, 0]),
            pointer(1, &[0x10, 5, 0, 3, 4]),
            pointer(2, &[POINTER_GONE]),
        ];
        for frame in &sent {
            hub.send_binary_to_conns(&[conn], frame.clone());
        }
        let delivered: Vec<_> = presence.pointers.try_iter().map(|f| f.bytes).collect();
        assert_eq!(
            delivered,
            [sent[3].clone(), sent[5].clone(), sent[4].clone()]
        );
        hub.send_binary_to_conns(&[conn], sent[0].clone());
        assert_eq!(presence.pointers.try_recv().unwrap().bytes, sent[0]);
    }

    fn drain(presence: &PresenceInbox) -> Vec<Arc<[u8]>> {
        presence
            .pointers
            .try_iter()
            .filter(PointerFrame::current)
            .map(|f| f.bytes)
            .collect()
    }

    #[test]
    fn test_gone_drops_the_senders_queued_selection_and_nothing_of_it_follows() {
        let hub = PlanHub::new();
        let (conn, _) = open(&hub);
        let presence = hub.register_presence(conn);
        let gone = pointer(1, &[POINTER_GONE]);
        for frame in [
            pointer(1, &[0, 5, 0, 7, 0, 0, 0, 0]),
            pointer(1, &[0x11, 5, 0, 2, 9]),
            gone.clone(),
        ] {
            hub.send_binary_to_conns(&[conn], frame);
        }
        assert_eq!(drain(&presence), std::slice::from_ref(&gone));

        // A selection queued after the gone is newer than it and is delivered after it.
        let other = pointer(2, &[0, 5, 0, 1, 0, 0, 0, 0]);
        let fresh = pointer(1, &[0x11, 5, 0, 3, 4]);
        for frame in [
            pointer(1, &[0x11, 5, 0, 2, 9]),
            other.clone(),
            gone.clone(),
            fresh.clone(),
        ] {
            hub.send_binary_to_conns(&[conn], frame);
        }
        assert_eq!(drain(&presence), [other, gone, fresh]);
    }

    #[test]
    fn test_queued_gone_is_delivered_after_the_anchors_change() {
        let hub = PlanHub::new();
        let (conn, _) = open(&hub);
        let presence = hub.register_presence(conn);
        let gone = pointer(3, &[POINTER_GONE]);
        hub.send_binary_to_conns(&[conn], pointer(4, &[0, 5, 0, 7, 0, 0, 0, 0]));
        hub.send_binary_to_conns(&[conn], pointer(3, &[0, 5, 0, 7, 0, 0, 0, 0]));
        hub.send_binary_to_conns(&[conn], gone.clone());
        hub.anchors_changed(conn);
        assert_eq!(drain(&presence), [gone]);
    }

    #[test]
    fn test_full_queue_keeps_replacing_queued_senders_without_growing() {
        let hub = PlanHub::new();
        let (conn, _) = open(&hub);
        let presence = hub.register_presence(conn);
        for slot in 0..POINTER_QUEUE_DEPTH as u16 + 4 {
            hub.send_binary_to_conns(&[conn], pointer(slot, &[0, 5, 0, 1, 0, 0, 0, 0]));
        }
        let newest = pointer(0, &[0, 5, 0, 99, 0, 0, 0, 0]);
        hub.send_binary_to_conns(&[conn], newest.clone());
        let delivered: Vec<_> = presence.pointers.try_iter().map(|f| f.bytes).collect();
        assert_eq!(delivered.len(), POINTER_QUEUE_DEPTH);
        assert_eq!(delivered[0], newest);
        // A sender dropped while the queue was full is queued again once there is room.
        let late = POINTER_QUEUE_DEPTH as u16 + 1;
        hub.send_binary_to_conns(&[conn], pointer(late, &[0, 5, 0, 2, 0, 0, 0, 0]));
        assert_eq!(presence.pointers.try_iter().count(), 1);
    }
}
