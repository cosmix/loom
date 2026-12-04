use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError, Weak};

use crate::plan_server::context::PlanContext;
use crate::plan_server::ids::ConnId;
use crate::plan_server::live::frame::{self, Kind};
use crate::plan_server::wire::live_writing::WritingMessage;
use crate::plan_server::wire::{live::LiveMessage, message::PlanMessage};

use super::{LiveDocs, LiveEvent};

#[derive(Clone, Debug)]
#[allow(
    clippy::large_enum_variant,
    reason = "The test sink exposes the wire variants by value"
)]
pub enum Sent {
    Json(PlanMessage),
    Binary(Vec<u8>),
}

#[derive(Default)]
pub struct Taps {
    sent: Mutex<HashMap<ConnId, Vec<Sent>>>,
    events: Mutex<Vec<LiveEvent>>,
}

impl Taps {
    pub fn sent(&self, conn: ConnId) -> Vec<Sent> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&conn)
            .cloned()
            .unwrap_or_default()
    }

    pub fn events(&self) -> Vec<LiveEvent> {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(super) fn record(&self, event: &LiveEvent) {
        self.events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(event.clone());
    }

    fn send(&self, conn: ConnId, value: Sent) {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(conn)
            .or_default()
            .push(value);
    }
}

#[derive(Clone)]
pub(super) enum Outbound {
    Hub(Weak<PlanContext>),
    Tapped(Arc<Taps>),
}

impl LiveDocs {
    pub fn send_writing(&self, to: &[ConnId], message: WritingMessage) {
        self.outbound.json(to, PlanMessage::LiveWriting(message));
    }
}

impl Outbound {
    pub(super) fn control(&self, conn: ConnId, message: LiveMessage) {
        self.json(&[conn], PlanMessage::Live(message));
    }

    fn json(&self, to: &[ConnId], message: PlanMessage) {
        match self {
            Self::Hub(ctx) => {
                if let Some(ctx) = ctx.upgrade() {
                    for &conn in to {
                        ctx.hub().send_to_conn(conn, &message);
                    }
                }
            }
            Self::Tapped(taps) => {
                for &conn in to {
                    taps.send(conn, Sent::Json(message.clone()));
                }
            }
        }
    }

    pub(super) fn fanout(&self, recipients: &[(ConnId, u16)], kind: Kind, payload: &[u8]) {
        let mut groups = HashMap::<u16, Vec<ConnId>>::new();
        for &(conn, channel) in recipients {
            groups.entry(channel).or_default().push(conn);
        }
        for (channel, ids) in groups {
            let frame = Arc::<[u8]>::from(frame::encode(kind, channel, payload));
            match self {
                Self::Hub(ctx) => {
                    if let Some(ctx) = ctx.upgrade() {
                        ctx.hub().send_binary_to_conns(&ids, frame);
                    }
                }
                Self::Tapped(taps) => {
                    for id in ids {
                        taps.send(id, Sent::Binary(frame.to_vec()));
                    }
                }
            }
        }
    }
}

#[derive(Default)]
pub(super) struct AckQueue {
    state: Arc<ReceiptWorker>,
}

#[derive(Default)]
struct ReceiptWorker {
    receipts: Mutex<Receipts>,
    sent: std::sync::Condvar,
}

#[derive(Default)]
struct Receipts {
    pending: HashMap<(ConnId, u16), Vec<u8>>,
    sending: Option<(ConnId, u16)>,
    running: bool,
}

impl AckQueue {
    pub(super) fn stage(&self, conn: ConnId, channel: u16, vector: Vec<u8>) {
        super::lock(&self.state.receipts)
            .pending
            .insert((conn, channel), vector);
    }

    pub(super) fn discard(&self, recipients: &[(ConnId, u16)]) {
        let mut state = super::lock(&self.state.receipts);
        for key in recipients {
            state.pending.remove(key);
        }
    }

    pub(super) fn wait_for_send(&self, recipients: &[(ConnId, u16)]) {
        let state = super::lock(&self.state.receipts);
        // A send already handed to the hub must finish before the refusal.
        drop(
            self.state
                .sent
                .wait_while(state, |s| {
                    s.sending.is_some_and(|key| recipients.contains(&key))
                })
                .unwrap_or_else(PoisonError::into_inner),
        );
    }

    pub(super) fn start(&self, outbound: &Outbound) {
        let mut state = super::lock(&self.state.receipts);
        if state.running || state.pending.is_empty() {
            return;
        }
        let queue = self.state.clone();
        let outbound = outbound.clone();
        match std::thread::Builder::new().spawn(move || queue.send_receipts(outbound)) {
            Ok(_) => state.running = true,
            Err(error) => {
                tracing::warn!(%error, "receipt worker unavailable; receipts remain queued")
            }
        }
    }
}

impl ReceiptWorker {
    fn send_receipts(&self, outbound: Outbound) {
        use base64::{engine::general_purpose::STANDARD, Engine};
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            let keys: Vec<_> = super::lock(&self.receipts)
                .pending
                .keys()
                .copied()
                .collect();
            for key @ (conn, channel) in keys {
                let mut state = super::lock(&self.receipts);
                let Some(vector) = state.pending.remove(&key) else {
                    continue;
                };
                state.sending = Some(key);
                drop(state);
                let sent = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    outbound.control(
                        conn,
                        LiveMessage::Ack {
                            channel,
                            state_vector: STANDARD.encode(vector),
                        },
                    );
                }));
                if sent.is_err() {
                    tracing::warn!("live receipt send panicked");
                }
                super::lock(&self.receipts).sending = None;
                self.sent.notify_all();
            }
            let mut state = super::lock(&self.receipts);
            if state.pending.is_empty() {
                state.running = false;
                return;
            }
        }
    }
}
