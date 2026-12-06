use super::*;
use crate::plan_server::live::frame::{self, Kind};
use crate::plan_server::wire::live::LiveMessage;
use std::panic::{catch_unwind, AssertUnwindSafe};
use yrs::sync::SyncMessage;
use yrs::updates::{decoder::Decode, encoder::Encode};

struct Dispatch {
    recipients: Vec<(ConnId, u16)>,
    payload: Vec<u8>,
    correction: Option<Vec<u8>>,
    batch: Option<EditBatch>,
}

impl Dispatch {
    fn new(recipients: Vec<(ConnId, u16)>, payload: Vec<u8>) -> Self {
        Self {
            recipients,
            payload,
            correction: None,
            batch: None,
        }
    }
}

enum Failure {
    Drop,
    Refuse(&'static str),
}

fn update_failure(error: anyhow::Error) -> Failure {
    if error.is::<yrs::TransactionAcqError>() {
        Failure::Drop
    } else {
        Failure::Refuse("invalid")
    }
}

fn subscribed(entry: &Entry, peer: &Peer, channel: u16) -> Result<(), Failure> {
    entry
        .subscribers
        .iter()
        .any(|s| s.ready && s.channel == channel && s.peer == *peer)
        .then_some(())
        .ok_or(Failure::Drop)
}

fn others(entry: &Entry, peer: &Peer, channel: u16) -> Vec<(ConnId, u16)> {
    entry
        .recipients()
        .into_iter()
        .filter(|r| *r != (peer.conn, channel))
        .collect()
}

fn decode_sync(bytes: &[u8]) -> Option<SyncMessage> {
    use yrs::encoding::read::{Cursor, Read};
    use yrs::sync::protocol::MSG_SYNC_STEP_1;
    let mut reader = Cursor::new(bytes);
    let kind = reader.read_var::<u8>().ok()?;
    let payload = reader.read_buf().ok()?;
    if kind == MSG_SYNC_STEP_1 {
        // yrs reserves the advertised count before reading the client/clock pairs.
        let mut vector = Cursor::new(payload);
        let count = vector.read_var::<u32>().ok()? as usize;
        if count > (payload.len() - vector.next) / 2 {
            return None;
        }
        for _ in 0..count {
            sync_update::client_id(&mut vector).ok()?;
            vector.read_var::<u32>().ok()?;
        }
    }
    if reader.has_content() {
        return None;
    }
    SyncMessage::decode_v1(bytes).ok()
}

impl LiveDocs {
    pub fn frame(&self, peer: &Peer, bytes: &[u8]) -> FrameOutcome {
        let Some((kind, channel, payload)) = frame::decode(bytes) else {
            return FrameOutcome::Dropped;
        };
        let Some((path, entry)) = self.channel_entry(peer, channel) else {
            return FrameOutcome::Dropped;
        };
        let result = catch_unwind(AssertUnwindSafe(|| match kind {
            Kind::Sync => self.sync(&path, &entry, peer, channel, payload),
            Kind::DocAwareness => {
                let colour = self.colour(&path, peer);
                let mut state = lock(&entry);
                subscribed(&state, peer, channel)?;
                if state.removed {
                    return Err(Failure::Drop);
                }
                let payload = self
                    .apply_awareness(&path, &mut state, peer, channel, payload, colour)
                    .ok_or(Failure::Drop)?;
                Ok(Dispatch::new(others(&state, peer, channel), payload))
            }
            _ => Err(Failure::Drop),
        }));
        match result {
            Ok(Ok(dispatch)) => self.send(peer, channel, kind, dispatch),
            Ok(Err(Failure::Drop)) => FrameOutcome::Dropped,
            Ok(Err(Failure::Refuse(reason))) => self.refuse(peer, channel, reason),
            Err(_) => {
                let recipients = self.drop_panicked_entry(&path, &entry);
                self.refuse_retired(&recipients);
                FrameOutcome::Refused(Refusal {
                    reason: "invalid".into(),
                })
            }
        }
    }

    fn drop_panicked_entry(&self, path: &Path, entry: &Arc<Mutex<Entry>>) -> Vec<(ConnId, u16)> {
        let mut registry = self.registry_mut();
        if !registry
            .entries
            .get(path)
            .is_some_and(|e| Arc::ptr_eq(e, entry))
        {
            return Vec::new();
        }
        let mut state = lock(entry);
        if !state.dirty {
            return self.retire(&mut registry, path, &mut state);
        }
        let recipients = self.detach(&mut registry, path, &mut state);
        drop(state);
        drop(registry);
        // Keep the dirty incarnation available to the scheduler if the write fails.
        if catch_unwind(AssertUnwindSafe(|| {
            self.write_now(path, WriteReason::LastClose)
        }))
        .is_err()
        {
            tracing::warn!(path = %path.display(), "writing panicked live document failed");
        }
        recipients
    }

    pub(super) fn refuse_retired(&self, recipients: &[(ConnId, u16)]) {
        self.acks.wait_for_send(recipients);
        for &(conn, channel) in recipients {
            self.outbound.control(
                conn,
                LiveMessage::EditRefused {
                    channel,
                    reason: "invalid".into(),
                },
            );
        }
    }

    fn sync(
        &self,
        path: &Path,
        entry: &Mutex<Entry>,
        peer: &Peer,
        channel: u16,
        bytes: &[u8],
    ) -> Result<Dispatch, Failure> {
        let message = decode_sync(bytes).ok_or(Failure::Refuse("invalid"))?;
        let update = match message {
            SyncMessage::SyncStep1(vector) => {
                let state = lock(entry);
                subscribed(&state, peer, channel)?;
                let txn = state.doc.try_transact().map_err(|_| Failure::Drop)?;
                let reply = SyncMessage::SyncStep2(txn.encode_state_as_update_v1(&vector));
                return Ok(Dispatch::new(vec![(peer.conn, channel)], reply.encode_v1()));
            }
            SyncMessage::SyncStep2(update) | SyncMessage::Update(update) => update,
        };
        self.apply_frame(path, entry, peer, channel, update)
    }

    fn apply_frame(
        &self,
        path: &Path,
        entry: &Mutex<Entry>,
        peer: &Peer,
        channel: u16,
        update: Vec<u8>,
    ) -> Result<Dispatch, Failure> {
        if (self.roles)(&peer.person, path).is_none_or(|role| role < FeatureRole::Editor) {
            return Err(Failure::Refuse("role"));
        }
        let editable = self
            .repo_path(path)
            .is_some_and(|repo_path| (self.editable)(&repo_path));
        let mut state = lock(entry);
        subscribed(&state, peer, channel)?;
        if state.removed || !editable {
            return Err(Failure::Refuse("locked"));
        }
        if update.len() > 2 * doc::MAX_EDIT_BYTES {
            return Err(Failure::Refuse("too_large"));
        }
        let author = Author::Person(peer.person.clone());
        let applied = sync_update::apply(&mut state, &update).map_err(update_failure)?;
        if applied.correction.is_none() {
            self.acks
                .stage(peer.conn, channel, applied.vector.encode_v1());
        }
        let mut dispatch = Dispatch::new(
            others(&state, peer, channel),
            SyncMessage::Update(update).encode_v1(),
        );
        dispatch.correction = applied
            .correction
            .map(|u| SyncMessage::Update(u).encode_v1());
        // Take the sequence only once the dispatch is ready to leave the unwind boundary.
        if !applied.hunks.is_empty() {
            dispatch.batch = Some(self.record_edit(
                &mut state,
                path,
                author,
                applied.hunks,
                applied.before_len,
                applied.after_len,
            ));
        }
        Ok(dispatch)
    }

    fn send(&self, peer: &Peer, channel: u16, kind: Kind, mut dispatch: Dispatch) -> FrameOutcome {
        self.outbound
            .fanout(&dispatch.recipients, kind, &dispatch.payload);
        let refused = if let Some(correction) = dispatch.correction {
            dispatch.recipients.push((peer.conn, channel));
            self.outbound
                .fanout(&dispatch.recipients, kind, &correction);
            true
        } else {
            false
        };
        if let Some(batch) = dispatch.batch {
            self.deliver(&batch);
            self.edited(&batch.path);
        }
        self.acks.start(&self.outbound);
        if refused {
            self.refuse(peer, channel, "too_large")
        } else {
            FrameOutcome::Applied
        }
    }

    fn refuse(&self, peer: &Peer, channel: u16, reason: &str) -> FrameOutcome {
        self.outbound.control(
            peer.conn,
            LiveMessage::EditRefused {
                channel,
                reason: reason.into(),
            },
        );
        FrameOutcome::Refused(Refusal {
            reason: reason.into(),
        })
    }
}
