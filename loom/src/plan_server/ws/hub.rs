//! Routing of planning messages to open WebSocket connections.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard, PoisonError};

use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::{BrowserId, ConnCtx, ConnId};
use crate::plan_server::wire::message::PlanMessage;

/// Frames a connection may fall behind before the hub drops it.
const QUEUE_DEPTH: usize = 64;

/// A boxed callback registered with [`PlanHub::on_open`].
pub type OpenHookFn = Box<dyn Fn(&ConnCtx) -> Vec<PlanMessage> + Send + Sync>;

type OpenHook = Arc<dyn Fn(&ConnCtx) -> Vec<PlanMessage> + Send + Sync>;
type CloseHook = Arc<dyn Fn(&ConnCtx) + Send + Sync>;

struct Entry {
    browser: BrowserId,
    person: Option<PersonId>,
    signed_out_on_drain: Arc<AtomicBool>,
    tx: mpsc::SyncSender<Arc<String>>,
}

/// Every open planning connection, keyed by its [`ConnId`], plus the hooks
/// that run when one opens or closes.
///
/// Delivery never blocks: each message is serialized once and `try_send`
/// to every target. A connection whose queue is full (or whose loop has
/// gone) is unregistered on the spot; dropping its sender ends its loop once
/// the queued frames are written, as the dashboard's `Hub::publish` drops
/// slow subscribers. Hooks run on a snapshot taken under the hook lock and
/// never under the connection lock, so a hook may call back into the hub.
pub struct PlanHub {
    conns: Mutex<HashMap<ConnId, Entry>>,
    open_hooks: Mutex<Vec<OpenHook>>,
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
            open_hooks: Mutex::new(Vec::new()),
            close_hooks: Mutex::new(Vec::new()),
        }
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
            person: conn.person.as_ref().map(|p| p.id.clone()),
            signed_out_on_drain: Arc::clone(&signed_out_on_drain),
            tx,
        };
        lock(&self.conns).insert(conn.id, entry);
        (rx, signed_out_on_drain)
    }

    pub fn unregister(&self, id: ConnId) {
        lock(&self.conns).remove(&id);
    }

    pub fn broadcast(&self, msg: &PlanMessage) {
        self.deliver(msg, |_, _| true);
    }

    pub fn send_to_conn(&self, id: ConnId, msg: &PlanMessage) {
        self.deliver(msg, |conn, _| *conn == id);
    }

    /// Every open tab of `browser`; dropped when it has none.
    pub fn send_to_browser(&self, browser: &BrowserId, msg: &PlanMessage) {
        self.deliver(msg, |_, entry| entry.browser == *browser);
    }

    pub(crate) fn send_to_person(&self, id: &PersonId, msg: &PlanMessage) {
        self.deliver(msg, |_, entry| entry.person.as_ref() == Some(id));
    }

    pub fn close_person_browser(&self, id: &PersonId, browser: &BrowserId) {
        self.sign_out(|entry| entry.person.as_ref() == Some(id) && &entry.browser == browser);
    }

    pub fn close_person(&self, id: &PersonId) {
        self.sign_out(|entry| entry.person.as_ref() == Some(id));
    }

    fn sign_out(&self, target: impl Fn(&Entry) -> bool) {
        let frame = Arc::new(PlanMessage::SignedOut.to_frame());
        lock(&self.conns).retain(|_, entry| {
            if !target(entry) {
                return true;
            }
            // A full queue still gets its final frame after the socket drains it.
            if let Err(mpsc::TrySendError::Full(_)) = entry.tx.try_send(Arc::clone(&frame)) {
                entry.signed_out_on_drain.store(true, Ordering::Release);
            }
            false
        });
    }

    /// Every open tab of every browser but `browser`.
    pub fn send_to_others(&self, browser: &BrowserId, msg: &PlanMessage) {
        self.deliver(msg, |_, entry| entry.browser != *browser);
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

    pub fn on_close(&self, f: Box<dyn Fn(&ConnCtx) + Send + Sync>) {
        lock(&self.close_hooks).push(Arc::from(f));
    }

    /// Run the `on_open` hooks in order and serialize what they return.
    pub fn open_frames(&self, conn: &ConnCtx) -> Vec<Arc<String>> {
        let hooks = lock(&self.open_hooks).clone();
        hooks
            .iter()
            .flat_map(|hook| hook(conn))
            .map(|msg| Arc::new(msg.to_frame()))
            .collect()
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

    /// Serialize `msg` once, queue it for every connection `target` selects,
    /// and unregister each selected connection that cannot take it.
    fn deliver(&self, msg: &PlanMessage, target: impl Fn(&ConnId, &Entry) -> bool) {
        let frame = Arc::new(msg.to_frame());
        lock(&self.conns).retain(|id, entry| {
            !target(id, entry) || entry.tx.try_send(Arc::clone(&frame)).is_ok()
        });
    }
}

/// The hub's maps stay consistent across a panic (every mutation is a
/// single insert, remove or push), so a poisoned lock is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::hosted::identity::open::nickname_person;
    use crate::plan_server::ids::PublicId;

    fn tab(id: u64, person: &PersonId, browser: &BrowserId) -> ConnCtx {
        ConnCtx {
            id: ConnId(id),
            browser: browser.clone(),
            public_id: PublicId::mint(),
            person: Some(Arc::new(nickname_person(person, &person.0).unwrap())),
            sign_out_url: None,
        }
    }

    #[test]
    fn test_person_delivery_and_sign_out_across_browsers() {
        let hub = PlanHub::new();
        let ada = PersonId("ada".into());
        let bo = PersonId("bo".into());
        let browser = BrowserId::mint().unwrap();
        let a = hub.register(&tab(1, &ada, &browser));
        let b = hub.register(&tab(2, &ada, &BrowserId::mint().unwrap()));
        let c = hub.register(&tab(3, &bo, &browser));
        let msg = PlanMessage::PressureOptionsChanged;
        hub.send_to_person(&ada, &msg);
        for rx in [&a, &b] {
            assert_eq!(rx.try_recv().unwrap().as_str(), msg.to_frame());
        }
        hub.close_person(&ada);
        for rx in [&a, &b] {
            assert_eq!(
                rx.try_recv().unwrap().as_str(),
                PlanMessage::SignedOut.to_frame()
            );
            assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        }
        assert_eq!(c.try_recv(), Err(mpsc::TryRecvError::Empty));
    }

    #[test]
    fn test_sign_out_after_a_full_queue_drains() {
        let hub = PlanHub::new();
        let person = PersonId("ada".into());
        let browser = BrowserId::mint().unwrap();
        let (rx, signed_out_on_drain) = hub.register_socket(&tab(1, &person, &browser));
        for _ in 0..QUEUE_DEPTH {
            hub.broadcast(&PlanMessage::PressureOptionsChanged);
        }
        hub.close_person_browser(&person, &browser);
        assert_eq!(rx.try_iter().count(), QUEUE_DEPTH);
        assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        assert!(signed_out_on_drain.load(Ordering::Acquire));
    }
}
