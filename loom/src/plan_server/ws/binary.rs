//! Reliable document frames, best-effort pointers, and the latest presenter view.

use std::collections::HashMap;
use std::sync::{mpsc, Arc, Mutex, Weak};

use super::{lock, ConnId, PlanHub, BINARY_QUEUE_DEPTH};
use crate::plan_server::live::frame::{
    self, Kind, POINTER_GONE, POINTER_LEFT, POINTER_MOUSE_TAGS, POINTER_SELECTION_TAGS,
};

const POINTER_QUEUE_DEPTH: usize = 32;

/// What a pointer frame replaces: a sender's mouse and "left" samples replace each other, its
/// selections replace each other, and a gone sample has its own class. A gone sample withdraws the
/// sender's queued mouse, "left" and selection samples, and a later mouse or "left" sample is
/// queued behind it, so no newer sample takes the gone's place in the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Class {
    Pointer,
    Selection,
    Gone,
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
    // False only for a gone sample that found the queue full: no queued frame delivers it, so the
    // next drain does (`PointerQueue::take_unqueued_gone`). A gone is never dropped.
    queued: bool,
}

/// The newest frame for each key that has a queued frame; the queued frame carrying the same
/// token delivers it. A queued frame whose token no longer matches was withdrawn. A slot has at
/// most one entry per class, so the table is bounded by the senders, one gone each.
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
        self.try_iter().next().ok_or(mpsc::TryRecvError::Empty)
    }

    pub fn try_iter(&self) -> impl Iterator<Item = PointerFrame> + '_ {
        self.rx
            .try_iter()
            .filter_map(|frame| self.newest(frame))
            .chain(std::iter::from_fn(|| self.take_unqueued_gone()))
    }

    /// A gone sample the full queue could not take, last in the drain: everything queued before
    /// it was withdrawn or is delivered ahead of it.
    fn take_unqueued_gone(&self) -> Option<PointerFrame> {
        let mut table = lock(&self.slots.table);
        let key = *table
            .latest
            .iter()
            .find(|(key, latest)| key.1 == Class::Gone && !latest.queued)?
            .0;
        let latest = table.latest.remove(&key)?;
        Some(PointerFrame {
            bytes: latest.bytes,
            anchors: None,
            key: None,
        })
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

fn queue_pointer(entry: &super::Entry, frame: &Arc<[u8]>, key: Option<Key>) {
    let Some(tx) = entry.pointers.get() else {
        return;
    };
    let gone = key.is_some_and(|(_, class)| class == Class::Gone);
    let anchors = (!gone).then(|| Arc::downgrade(&lock(&entry.anchors)));
    let Some(key @ (slot, _)) = key else {
        let _ = tx.try_send(PointerFrame {
            bytes: frame.clone(),
            anchors,
            key: None,
        });
        return;
    };
    // Hold the table across the send so the reader cannot take the frame before its entry.
    let mut table = lock(&entry.view.table);
    // The client clears the sender's selection and position on gone: a sample queued before the
    // gone must not be delivered after it, so a later one takes a new place behind the gone.
    if gone {
        table.latest.remove(&(slot, Class::Selection));
        table.latest.remove(&(slot, Class::Pointer));
    }
    if let Some(queued) = table.latest.get_mut(&key) {
        queued.bytes = frame.clone();
        queued.anchors = anchors.clone();
    }
    // A gone that found the queue full goes first. While it cannot, a later sample of the slot
    // is dropped: queued now, it would be delivered ahead of the gone and then be cleared by it.
    if !queue_unqueued_gone(&mut table, tx, slot) || table.latest.contains_key(&key) {
        return;
    }
    queue_new(&mut table, tx, frame, anchors, key);
}

/// Gives a sample with no queued entry of its key a place in the table and the queue.
fn queue_new(
    table: &mut Table,
    tx: &mpsc::SyncSender<PointerFrame>,
    frame: &Arc<[u8]>,
    anchors: Anchors,
    key: Key,
) {
    let gone = key.1 == Class::Gone;
    let token = table.next;
    table.next += 1;
    let latest = Latest {
        bytes: frame.clone(),
        anchors: anchors.clone(),
        token,
        queued: true,
    };
    table.latest.insert(key, latest);
    let queued = PointerFrame {
        bytes: frame.clone(),
        anchors,
        key: Some((key, token)),
    };
    if tx.try_send(queued).is_err() {
        // Full or closed: nothing will deliver the entry, except a gone, which the next drain does.
        if gone {
            if let Some(latest) = table.latest.get_mut(&key) {
                latest.queued = false;
            }
        } else {
            table.latest.remove(&key);
        }
    }
}

/// Queues the slot's gone sample that found the queue full; false while the queue still is.
fn queue_unqueued_gone(table: &mut Table, tx: &mpsc::SyncSender<PointerFrame>, slot: u16) -> bool {
    let key = (slot, Class::Gone);
    let token = table.next;
    let Some(latest) = table.latest.get_mut(&key).filter(|latest| !latest.queued) else {
        return true;
    };
    let queued = PointerFrame {
        bytes: latest.bytes.clone(),
        anchors: None,
        key: Some((key, token)),
    };
    if tx.try_send(queued).is_err() {
        return false;
    }
    latest.token = token;
    latest.queued = true;
    table.next += 1;
    true
}

/// The sender slot and class of a stamped pointer payload (`[slot u16 LE] ++ sample`).
fn pointer_key(stamped: &[u8]) -> Option<Key> {
    let [lo, hi, sample @ ..] = stamped else {
        return None;
    };
    let slot = u16::from_le_bytes([*lo, *hi]);
    if sample == [POINTER_GONE] {
        return Some((slot, Class::Gone));
    }
    if sample == [POINTER_LEFT] {
        return Some((slot, Class::Pointer));
    }
    // The registry relays validated samples only, so the tag alone names the class.
    match sample.first()? {
        tag if POINTER_MOUSE_TAGS.contains(tag) => Some((slot, Class::Pointer)),
        tag if POINTER_SELECTION_TAGS.contains(tag) => Some((slot, Class::Selection)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "binary_tests.rs"]
mod tests;
