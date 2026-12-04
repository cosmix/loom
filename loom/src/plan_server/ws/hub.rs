//! Routing of planning messages to open WebSocket connections.

use std::collections::HashMap;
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
/// that run when one opens or closes.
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
            close_hooks: Mutex::new(Vec::new()),
        }
    }

    pub fn set_filter(&self, filter: Arc<FrameFilter>) {
        *lock(&self.filter) = Some(filter);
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
    ) {
        let filter = lock(&self.filter).clone();
        let Some(filter) = filter else {
            let frame = Arc::new(msg.to_frame());
            lock(&self.conns).retain(|id, entry| !target(id, entry) || entry.send(&frame));
            return;
        };
        let Some(scope) = filter.scope_of(msg) else {
            return;
        };
        if scope == FrameScope::Direct && !addressed {
            emit(&OpEvent::Note {
                message: "a direct frame was broadcast".into(),
            });
            return;
        }

        let recipients: Vec<_> = lock(&self.conns)
            .iter()
            .filter(|(id, entry)| target(id, entry))
            .map(|(id, entry)| (*id, entry.clone()))
            .collect();
        let mut frames = Vec::new();
        let mut by_person = HashMap::new();
        let mut failed = Vec::new();
        for (id, entry) in recipients {
            let Some(person) = &entry.person else {
                continue;
            };
            let frame = by_person.entry(person.id.clone()).or_insert_with(|| {
                filter
                    .for_person(person, &scope, msg)
                    .map(|view| shared_frame(view, &mut frames))
            });
            if frame.as_ref().is_some_and(|frame| !entry.send(frame)) {
                failed.push((id, entry));
            }
        }
        self.remove_failed(failed);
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
mod tests {
    use super::*;
    use crate::plan_server::hosted::identity::open::nickname_person;
    use crate::plan_server::ids::PublicId;
    use crate::plan_server::wire::chat::ChatFrame;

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
    fn test_direct_frames_require_an_address_and_a_signed_in_recipient() {
        let dir = tempfile::tempdir().unwrap();
        let _config = crate::user_config::redirect_user_config(dir.path().join("config.toml"));
        let ctx = crate::plan_server::context::PlanContext::for_test(dir.path());
        let hub = ctx.hub();
        hub.set_filter(Arc::new(FrameFilter::new(&ctx)));
        let browser = BrowserId::mint().unwrap();
        let ada = tab(10, &PersonId("ada".into()), &browser);
        let anonymous = ctx.conn_ctx(browser.clone());
        let signed_in = hub.register(&ada);
        let unsigned = hub.register(&anonymous);
        let direct = PlanMessage::SignedOut;
        hub.broadcast(&direct);
        hub.send_to_others(&BrowserId::mint().unwrap(), &direct);
        assert_eq!(signed_in.try_recv(), Err(mpsc::TryRecvError::Empty));
        let other = hub.register(&tab(
            20,
            &PersonId("bo".into()),
            &BrowserId::mint().unwrap(),
        ));
        let returned = PlanMessage::Chat(Box::new(ChatFrame::QueueReturned {
            texts: vec!["private input".into()],
            cause: None,
        }));
        hub.send_to_browser(&browser, &returned);
        hub.send_to_holder(Some(&browser), &returned);
        for _ in 0..2 {
            assert_eq!(signed_in.try_recv().unwrap().as_str(), returned.to_frame());
        }
        assert_eq!(other.try_recv(), Err(mpsc::TryRecvError::Empty));
        hub.send_to_conn(ada.id, &direct);
        hub.send_to_conn(anonymous.id, &direct);
        assert_eq!(signed_in.try_recv().unwrap().as_str(), direct.to_frame());
        assert_eq!(unsigned.try_recv(), Err(mpsc::TryRecvError::Empty));
        hub.on_open(Box::new(|_| vec![PlanMessage::SignedOut]));
        assert_eq!(hub.open_frames(&ada), vec![Arc::new(direct.to_frame())]);
        assert!(hub.open_frames(&anonymous).is_empty());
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
