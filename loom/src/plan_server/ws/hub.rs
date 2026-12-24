//! Routing of planning messages to open WebSocket connections.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use crate::plan_server::hosted::access::{FrameFilter, FrameScope};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::oplog::{emit, OpEvent};
use crate::plan_server::ids::{BrowserId, ConnCtx, ConnId};
use crate::plan_server::wire::message::PlanMessage;

#[path = "binary.rs"]
mod binary;
pub(super) use binary::PresenceInbox;

/// Frames a connection may fall behind before the hub drops it.
pub(crate) const QUEUE_DEPTH: usize = 64;
pub(crate) const BINARY_QUEUE_DEPTH: usize = 256;

/// A boxed callback registered with [`PlanHub::on_open`].
pub type OpenHookFn = Box<dyn Fn(&ConnCtx) -> Vec<PlanMessage> + Send + Sync>;

type OpenHook = Arc<dyn Fn(&ConnCtx) -> Vec<PlanMessage> + Send + Sync>;
type OpenedHook = Arc<dyn Fn(&ConnCtx) + Send + Sync>;
type CloseHook = Arc<dyn Fn(&ConnCtx) + Send + Sync>;

struct Entry {
    browser: BrowserId,
    person: Option<Arc<Person>>,
    signed_out_on_drain: Arc<AtomicBool>,
    binary: OnceLock<mpsc::SyncSender<Arc<[u8]>>>,
    pointers: OnceLock<mpsc::SyncSender<binary::PointerFrame>>,
    view: binary::ViewSlot,
    anchors: Mutex<Arc<()>>,
    tx: Mutex<Option<mpsc::SyncSender<Arc<String>>>>,
}

impl Entry {
    fn person_id(&self) -> Option<&PersonId> {
        self.person.as_ref().map(|person| &person.id)
    }

    fn send(&self, frame: &Arc<String>) -> bool {
        lock(&self.tx)
            .as_ref()
            .is_some_and(|tx| tx.try_send(frame.clone()).is_ok())
    }
}

/// Every open planning connection, keyed by its [`ConnId`], plus the hooks
/// that run when one opens, finishes opening or closes.
///
/// Each distinct frame is serialized once and queued for its recipients.
/// A connection whose queue is full (or whose loop has
/// gone) is unregistered on the spot; dropping its sender ends its loop once
/// the queued frames are written, as the dashboard's `Hub::publish` drops
/// slow subscribers. Hooks run on a snapshot taken under the hook lock and
/// never under the connection lock, so a hook may call back into the hub.
pub struct PlanHub {
    conns: Mutex<HashMap<ConnId, Arc<Entry>>>,
    filter: Mutex<Option<Arc<FrameFilter>>>,
    open_hooks: Mutex<Vec<OpenHook>>,
    opened_hooks: Mutex<Vec<OpenedHook>>,
    close_hooks: Mutex<Vec<CloseHook>>,
}

impl Default for PlanHub {
    fn default() -> Self {
        Self::new()
    }
}

impl PlanHub {
    pub fn new() -> Self {
        Self {
            conns: Mutex::new(HashMap::new()),
            filter: Mutex::default(),
            open_hooks: Mutex::new(Vec::new()),
            opened_hooks: Mutex::new(Vec::new()),
            close_hooks: Mutex::new(Vec::new()),
        }
    }

    pub fn set_filter(&self, filter: Arc<FrameFilter>) {
        *lock(&self.filter) = Some(filter);
    }

    /// Every registered connection, signed in or not.
    pub fn connections(&self) -> Vec<ConnId> {
        lock(&self.conns).keys().copied().collect()
    }

    pub fn signed_in_connections(&self) -> Vec<ConnId> {
        lock(&self.conns)
            .iter()
            .filter_map(|(id, entry)| entry.person.as_ref().map(|_| *id))
            .collect()
    }

    /// Start routing to `conn`; the receiver yields its outbound frames.
    pub fn register(&self, conn: &ConnCtx) -> mpsc::Receiver<Arc<String>> {
        self.register_socket(conn).0
    }

    pub(super) fn register_socket(
        &self,
        conn: &ConnCtx,
    ) -> (mpsc::Receiver<Arc<String>>, Arc<AtomicBool>) {
        let (tx, rx) = mpsc::sync_channel(QUEUE_DEPTH);
        let signed_out_on_drain = Arc::new(AtomicBool::new(false));
        let entry = Entry {
            browser: conn.browser.clone(),
            person: conn.person.clone(),
            signed_out_on_drain: Arc::clone(&signed_out_on_drain),
            binary: OnceLock::new(),
            pointers: OnceLock::new(),
            view: Default::default(),
            anchors: Mutex::default(),
            tx: Mutex::new(Some(tx)),
        };
        lock(&self.conns).insert(conn.id, Arc::new(entry));
        (rx, signed_out_on_drain)
    }

    pub fn unregister(&self, id: ConnId) {
        if let Some(entry) = lock(&self.conns).remove(&id) {
            lock(&entry.tx).take();
        }
    }

    pub fn broadcast(&self, msg: &PlanMessage) {
        self.deliver(msg, false, |_, _| true);
    }

    pub fn send_to_conn(&self, id: ConnId, msg: &PlanMessage) {
        self.deliver(msg, true, |conn, _| *conn == id);
    }

    /// [`Self::send_to_conn`] that reports whether the frame was queued: false when `id` is not
    /// registered, may not read it, or has a full queue and was unregistered for it. That
    /// removal runs no hook, so a caller may hold a lock its close hook takes.
    pub fn queue_for_conn(&self, id: ConnId, msg: &PlanMessage) -> bool {
        self.deliver(msg, true, |conn, _| *conn == id)
    }

    /// One frame to a set of connections: its scope is computed once and each distinct
    /// per-person view is serialized once, with the same read filter as [`Self::send_to_conn`].
    pub fn send_to_conns(&self, ids: &HashSet<ConnId>, msg: &PlanMessage) {
        if !ids.is_empty() {
            self.deliver(msg, true, |conn, _| ids.contains(conn));
        }
    }

    /// Every open tab of `browser`; dropped when it has none.
    pub fn send_to_browser(&self, browser: &BrowserId, msg: &PlanMessage) {
        self.deliver(msg, true, |_, entry| entry.browser == *browser);
    }

    pub(crate) fn send_to_person(&self, id: &PersonId, msg: &PlanMessage) {
        self.deliver(msg, true, |_, entry| entry.person_id() == Some(id));
    }

    pub fn close_person_browser(&self, id: &PersonId, browser: &BrowserId) {
        self.sign_out(|entry| entry.person_id() == Some(id) && &entry.browser == browser);
    }

    pub fn close_person(&self, id: &PersonId) {
        self.sign_out(|entry| entry.person_id() == Some(id));
    }

    fn sign_out(&self, target: impl Fn(&Entry) -> bool) {
        let frame = Arc::new(PlanMessage::SignedOut.to_frame());
        lock(&self.conns).retain(|_, entry| {
            if !target(entry) {
                return true;
            }
            // A full queue still gets its final frame after the socket drains it.
            if let Some(tx) = lock(&entry.tx).take() {
                if let Err(mpsc::TrySendError::Full(_)) = tx.try_send(Arc::clone(&frame)) {
                    entry.signed_out_on_drain.store(true, Ordering::Release);
                }
            }
            false
        });
    }

    /// Every open tab of every browser but `browser`.
    pub fn send_to_others(&self, browser: &BrowserId, msg: &PlanMessage) {
        self.deliver(msg, false, |_, entry| entry.browser != *browser);
    }

    /// Every open tab of the authoring holder; dropped when there is no
    /// holder or the holder has no tab open. A returning tab gets current
    /// state from the `on_open` hooks.
    pub fn send_to_holder(&self, holder: Option<&BrowserId>, msg: &PlanMessage) {
        if let Some(browser) = holder {
            self.send_to_browser(browser, msg);
        }
    }

    /// Add a hook whose messages open every new connection, after the
    /// messages of hooks added before it.
    pub fn on_open(&self, f: OpenHookFn) {
        lock(&self.open_hooks).push(Arc::from(f));
    }

    /// Add a hook that runs once a connection's opening frames are written to its socket.
    pub fn on_opened(&self, f: Box<dyn Fn(&ConnCtx) + Send + Sync>) {
        lock(&self.opened_hooks).push(Arc::from(f));
    }

    pub fn on_close(&self, f: Box<dyn Fn(&ConnCtx) + Send + Sync>) {
        lock(&self.close_hooks).push(Arc::from(f));
    }

    /// Run the `on_open` hooks in order and serialize what they return.
    pub fn open_frames(&self, conn: &ConnCtx) -> Vec<Arc<String>> {
        let hooks = lock(&self.open_hooks).clone();
        let filter = lock(&self.filter).clone();
        hooks
            .iter()
            .flat_map(|hook| hook(conn))
            .filter_map(|msg| {
                let frame = match &filter {
                    Some(filter) => {
                        let scope = filter.scope_of(&msg)?;
                        filter.for_person(conn.person.as_deref()?, &scope, &msg)?
                    }
                    None => msg,
                };
                Some(Arc::new(frame.to_frame()))
            })
            .collect()
    }

    /// Run the `on_opened` hooks in order.
    pub fn opened(&self, conn: &ConnCtx) {
        let hooks = lock(&self.opened_hooks).clone();
        for hook in &hooks {
            hook(conn);
        }
    }

    /// Run the `on_close` hooks in order.
    pub fn closed(&self, conn: &ConnCtx) {
        let hooks = lock(&self.close_hooks).clone();
        for hook in &hooks {
            hook(conn);
        }
    }

    pub fn connections_of(&self, browser: &BrowserId) -> usize {
        lock(&self.conns)
            .values()
            .filter(|entry| entry.browser == *browser)
            .count()
    }

    fn deliver(
        &self,
        msg: &PlanMessage,
        addressed: bool,
        target: impl Fn(&ConnId, &Entry) -> bool,
    ) -> bool {
        let filter = lock(&self.filter).clone();
        let Some(filter) = filter else {
            return self.deliver_unfiltered(msg, target);
        };
        let Some(scope) = filter.scope_of(msg) else {
            return false;
        };
        if scope == FrameScope::Direct && !addressed {
            emit(&OpEvent::Note {
                message: "a direct frame was broadcast".into(),
            });
            return false;
        }

        let recipients: Vec<_> = lock(&self.conns)
            .iter()
            .filter(|(id, entry)| target(id, entry))
            .map(|(id, entry)| (*id, entry.clone()))
            .collect();
        let mut frames = Vec::new();
        let mut by_person = HashMap::new();
        let mut failed = Vec::new();
        let mut queued = false;
        for (id, entry) in recipients {
            let Some(person) = &entry.person else {
                continue;
            };
            let frame = by_person.entry(person.id.clone()).or_insert_with(|| {
                filter
                    .for_person(person, &scope, msg)
                    .map(|view| shared_frame(view, &mut frames))
            });
            match frame.as_ref().map(|frame| entry.send(frame)) {
                Some(true) => queued = true,
                Some(false) => failed.push((id, entry)),
                None => {}
            }
        }
        self.remove_failed(failed);
        queued
    }

    /// [`Self::deliver`] with no read filter: every target gets the same frame.
    fn deliver_unfiltered(
        &self,
        msg: &PlanMessage,
        target: impl Fn(&ConnId, &Entry) -> bool,
    ) -> bool {
        let frame = Arc::new(msg.to_frame());
        let mut queued = false;
        lock(&self.conns).retain(|id, entry| {
            if !target(id, entry) {
                return true;
            }
            let sent = entry.send(&frame);
            queued |= sent;
            sent
        });
        queued
    }

    fn remove_failed(&self, failed: Vec<(ConnId, Arc<Entry>)>) {
        if failed.is_empty() {
            return;
        }
        let mut conns = lock(&self.conns);
        for (id, entry) in failed {
            if conns
                .get(&id)
                .is_some_and(|current| Arc::ptr_eq(current, &entry))
            {
                conns.remove(&id);
                lock(&entry.tx).take();
            }
        }
    }
}

fn shared_frame(view: PlanMessage, frames: &mut Vec<(PlanMessage, Arc<String>)>) -> Arc<String> {
    if let Some((_, frame)) = frames.iter().find(|(previous, _)| *previous == view) {
        return frame.clone();
    }
    let frame = Arc::new(view.to_frame());
    frames.push((view, frame.clone()));
    frame
}

/// The hub's maps stay consistent across a panic (every mutation is a
/// single insert, remove or push), so a poisoned lock is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "hub_tests.rs"]
mod tests;
