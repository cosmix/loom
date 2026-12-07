//! Bridge listeners enqueue observations. A request completes after its entire worker step.
use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use super::{
    list, presence,
    records::{ChatRecord, ChatState, MessageState},
    room,
};
use crate::plan_server::{
    context::PlanContext,
    hosted::identity::{Person, PersonId},
    ids::{ConnCtx, ConnId},
    records::Records,
    wire::chat::{ChatCommand, RoomFrame},
};
use crate::plan_session::{
    bridge::{Bridge, BridgeEvent, StartRequest},
    model::{ChatDelta, SessionState},
};
use anyhow::{ensure, Context, Result};

/// Chat wiring supplies the normal authoring guidance, scope, session owner and write grant.
pub(crate) type RoomStart = fn(&Arc<PlanContext>, &ChatRecord, String) -> Result<StartRequest>;
pub(super) type Attribution = Arc<Mutex<HashMap<String, (String, Option<PersonId>)>>>;
/// Features whose chat list changed since the worker last published them.
pub(super) type PendingLists = Arc<Mutex<BTreeSet<String>>>;
type Reply = mpsc::Sender<Result<()>>;

enum Work {
    Flush(Reply),
    Deliver(String, Reply),
    Command(ConnId, Arc<Person>, ChatCommand, Reply),
    Event(BridgeEvent),
    Delta(String, ChatDelta),
    /// Wakes the worker for [`PendingLists`].
    Lists,
}

pub(super) struct Client(mpsc::Sender<Work>, Attribution, PendingLists);

/// Also usable by the hosted chat publisher on the bridge listener thread.
pub(crate) fn room_for_session(ctx: &PlanContext, session: &str) -> Option<String> {
    turn_context(ctx, session)
        .map(|(chat, _)| chat)
        .or_else(|| crate::plan_server::chat::retained_room(ctx, session))
}

pub(crate) fn turn_context(ctx: &PlanContext, session: &str) -> Option<(String, Option<PersonId>)> {
    let client = ctx.services().chat_state().rooms.worker.get()?;
    client
        .1
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(session)
        .cloned()
}

fn request(ctx: &PlanContext, work: impl FnOnce(Reply) -> Work) -> Result<()> {
    let client = ctx
        .services()
        .chat_state()
        .rooms
        .worker
        .get()
        .context("Room worker unavailable.")?;
    let (tx, rx) = mpsc::channel();
    client
        .0
        .send(work(tx))
        .map_err(|_| anyhow::anyhow!("Room worker stopped."))?;
    rx.recv().context("Room worker stopped.")?
}

/// Wait for the worker to commit events that the draining bridge already published.
pub(crate) fn flush(ctx: &PlanContext) -> Result<()> {
    request(ctx, Work::Flush)
}

/// Event subscribers run on the emitting thread, which may hold no records work (D18):
/// the list is read and pushed by the worker, once per feature for a burst of changes.
/// The set is shared so a change emitted on the worker itself is published before the
/// worker answers the request that caused it.
pub(super) fn refresh_list_later(ctx: &PlanContext, feature: &str) {
    if let Some(client) = ctx.services().chat_state().rooms.worker.get() {
        let fresh = client
            .2
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(feature.into());
        if fresh {
            let _ = client.0.send(Work::Lists);
        }
    }
}

pub(super) fn handoff(ctx: &PlanContext, chat: String) -> Result<()> {
    request(ctx, |reply| Work::Deliver(chat, reply))
}

pub(super) fn command(ctx: &PlanContext, conn: &ConnCtx, cmd: ChatCommand) -> Result<()> {
    let person = conn.person.clone().context("Sign in first.")?;
    request(ctx, |reply| Work::Command(conn.id, person, cmd, reply))
}

pub(crate) fn install(
    ctx: &Arc<PlanContext>,
    bridge: &Arc<Bridge>,
    start: RoomStart,
) -> Result<()> {
    let store = Records::of(ctx).context("Room worker requires a hosted planner.")?;
    let (tx, rx) = mpsc::channel();
    let attribution = Attribution::default();
    let lists = PendingLists::default();
    let worker = Worker {
        bridge: bridge.clone(),
        store,
        attribution: attribution.clone(),
        start,
        dirty: HashMap::new(),
        lists: lists.clone(),
        sent_items: HashMap::new(),
        #[cfg(test)]
        before_send: None,
    };
    let weak = Arc::downgrade(ctx);
    let stop = Arc::new(AtomicBool::new(false));
    let stopping = stop.clone();
    let handle = std::thread::Builder::new()
        .name("loom-plan-rooms".into())
        .spawn(move || worker.run(weak, rx, stopping))
        .context("start room worker")?;
    ctx.own_worker("loom-plan-rooms", handle, Some(stop));
    ensure!(
        ctx.services()
            .chat_state()
            .rooms
            .worker
            .set(Client(tx.clone(), attribution, lists))
            .is_ok(),
        "Room worker already installed."
    );
    let events = tx.clone();
    bridge.subscribe(Box::new(move |event| {
        let _ = events.send(Work::Event(event.clone()));
    }));
    bridge.subscribe_chat_sessions(Box::new(move |session, delta| {
        let _ = tx.send(Work::Delta(session.into(), delta.clone()));
    }));
    room::install_shutdown(ctx);
    room::install_feature_hook(ctx);
    list::install(ctx);
    Ok(())
}

pub(super) struct Worker {
    pub bridge: Arc<Bridge>,
    pub store: Arc<Records>,
    pub attribution: Attribution,
    pub start: RoomStart,
    dirty: HashMap<(String, String), Instant>,
    pub(super) lists: PendingLists,
    pub(super) sent_items: HashMap<String, super::local_delivery::SentItem>,
    #[cfg(test)]
    pub(super) before_send: Option<Box<dyn Fn() + Send>>,
}

impl Worker {
    fn run(mut self, weak: Weak<PlanContext>, rx: mpsc::Receiver<Work>, stop: Arc<AtomicBool>) {
        let mut tick = Instant::now() + Duration::from_secs(1);
        while !stop.load(Ordering::Acquire) {
            // Pending lists go out as soon as the queue is momentarily empty.
            let wait = if self.pending_lists().is_empty() {
                tick.saturating_duration_since(Instant::now())
            } else {
                Duration::ZERO
            };
            let work = rx.recv_timeout(wait);
            let Some(ctx) = weak.upgrade() else { break };
            let result = match work {
                Ok(work) => self.step(&ctx, work),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    self.publish_lists(&ctx);
                    Ok(())
                }
            };
            if let Err(error) = result {
                tracing::warn!(%error, "room update failed");
            }
            if Instant::now() >= tick {
                room::tick(&ctx, Instant::now());
                if let Err(error) = self.tick(&ctx) {
                    tracing::warn!(%error, "room tick failed");
                }
                tick = Instant::now() + Duration::from_secs(1);
            }
        }
    }

    fn step(&mut self, ctx: &Arc<PlanContext>, work: Work) -> Result<()> {
        match work {
            Work::Flush(reply) => {
                self.publish_lists(ctx);
                let _ = reply.send(Ok(()));
            }
            Work::Deliver(chat, reply) => {
                let result = self.deliver(ctx, &chat);
                self.publish_lists(ctx);
                let _ = reply.send(result);
            }
            Work::Command(conn, person, cmd, reply) => {
                let result = self.control(ctx, conn, &person, cmd);
                self.publish_lists(ctx);
                let _ = reply.send(result);
            }
            Work::Event(event) => self.event(ctx, event)?,
            Work::Delta(id, delta) => self.delta(ctx, &id, delta)?,
            Work::Lists => {}
        }
        Ok(())
    }

    fn pending_lists(&self) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
        self.lists.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A request's reply waits for the lists its own changes queued.
    fn publish_lists(&self, ctx: &PlanContext) {
        let features = std::mem::take(&mut *self.pending_lists());
        for feature in features {
            if let Err(error) = list::refresh_list(ctx, &feature) {
                tracing::warn!(%error, "could not publish updated room list");
            }
        }
    }

    pub(super) fn attribute(&self, session: &str, chat: &str, asker: Option<PersonId>) {
        self.attribution
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(session.into(), (chat.into(), asker));
    }

    pub(super) fn forget(&self, session: &str) {
        self.attribution
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(session);
    }

    fn chat_of(&self, session: &str) -> Option<String> {
        self.attribution
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(session)
            .map(|(chat, _)| chat.clone())
    }

    fn delta(&mut self, ctx: &Arc<PlanContext>, session: &str, delta: ChatDelta) -> Result<()> {
        let Some(chat) = self.chat_of(session) else {
            return Ok(());
        };
        match &delta {
            ChatDelta::ItemAdded { turn_id, item } | ChatDelta::ItemReplaced { turn_id, item } => {
                self.dirty
                    .entry((session.into(), turn_id.clone()))
                    .or_insert_with(Instant::now);
                if matches!(item, crate::plan_session::model::Item::Permission { .. }) {
                    self.ensure_turn(ctx, &chat, session, turn_id)?;
                    presence::card(self, ctx, &chat, session, turn_id, item)?;
                }
                self.delivery_item(ctx, &chat, session, item)?;
            }
            ChatDelta::ItemRemoved { turn_id, .. } => {
                self.dirty
                    .entry((session.into(), turn_id.clone()))
                    .or_insert_with(Instant::now);
            }
            ChatDelta::Queue { .. } | ChatDelta::Cleared => return Ok(()),
            _ => {}
        }
        room::conversation(
            ctx,
            &chat,
            RoomFrame::Turn {
                chat: chat.clone(),
                delta,
            },
        );
        Ok(())
    }

    fn tick(&mut self, ctx: &PlanContext) -> Result<()> {
        let due: Vec<_> = self
            .dirty
            .iter()
            .filter(|(_, since)| since.elapsed() >= Duration::from_secs(2))
            .map(|(key, _)| key.clone())
            .collect();
        for (session, turn) in due {
            // One turn's failed write must not hold back the others or the prompt raise.
            // The turn stays dirty, so the next tick retries it.
            match self.store_items(ctx, &session, &turn) {
                Ok(()) => {
                    self.dirty.remove(&(session, turn));
                }
                Err(error) => {
                    tracing::warn!(%error, %session, %turn, "could not record room turn items");
                }
            }
        }
        presence::raise(ctx, &self.store)
    }

    fn event(&mut self, ctx: &Arc<PlanContext>, event: BridgeEvent) -> Result<()> {
        let session = match &event {
            BridgeEvent::Waiting { session, .. } => session,
            BridgeEvent::TurnStarted { id, .. }
            | BridgeEvent::TurnEnded { id, .. }
            | BridgeEvent::State { id, .. }
            | BridgeEvent::Ended { id, .. } => id,
            _ => return Ok(()),
        }
        .clone();
        let Some(chat) = self.chat_of(&session) else {
            return Ok(());
        };
        match event {
            BridgeEvent::Waiting { waiting, .. } => {
                let state = if waiting {
                    MessageState::WaitingForClaude
                } else {
                    MessageState::Delivered
                };
                self.waiting(ctx, &chat, &session, state)?;
            }
            BridgeEvent::TurnStarted {
                turn_id,
                delivery: Some(item),
                ..
            } => self.started(ctx, &chat, &session, &turn_id, Some(&item))?,
            BridgeEvent::TurnEnded { turn_id, .. } => {
                self.ensure_turn(ctx, &chat, &session, &turn_id)?;
                self.dirty.remove(&(session.clone(), turn_id.clone()));
                if ctx.is_stopping() {
                    self.write_items(&session, &turn_id)?;
                } else {
                    self.ended(ctx, &chat, &session, &turn_id)?;
                }
            }
            BridgeEvent::State { state, .. } => self.state(ctx, &chat, state)?,
            BridgeEvent::Ended { cause, .. } => {
                self.finish_session(ctx, &chat, &session, cause)?;
                self.sent_items.remove(&session);
                self.forget(&session);
                self.publish_end(ctx, &chat)?;
            }
            _ => {}
        }
        Ok(())
    }

    fn state(&self, ctx: &Arc<PlanContext>, chat: &str, state: SessionState) -> Result<()> {
        let value = match state {
            SessionState::Starting => ChatState::Starting,
            SessionState::Idle => ChatState::Idle,
            SessionState::Working => ChatState::Working,
            SessionState::Permission => ChatState::NeedsAnswer,
            SessionState::Ending => ChatState::WrappingUp,
            _ => return Ok(()),
        };
        self.store.write(|tx| -> Result<_> {
            tx.execute(
                "UPDATE chats SET state=?2 WHERE id=?1 AND state NOT IN ('ended','wrapping_up')",
                [chat, value.as_str()],
            )?;
            Ok(())
        })?;
        room::changed(ctx, chat)?;
        if state == SessionState::Idle && !ctx.is_stopping() {
            self.deliver(ctx, chat)?;
        }
        Ok(())
    }
}

pub(super) fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

#[cfg(test)]
#[path = "tests_worker.rs"]
mod tests;
