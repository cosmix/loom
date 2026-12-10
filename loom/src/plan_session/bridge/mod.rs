//! The bridge: owns the live planning sessions, their state machines, message queues, permission requests, endings and recovery.
//!
//! Concurrency: one `Mutex<Inner>` holds every session. Commands and the driver change it in
//! short steps and never call the host, the turn pins or the filesystem while they hold it; a
//! step queues its events and chat deltas in the outbox, and `flush` hands them to the
//! listeners after the lock is released, in order, from one thread at a time. A listener may
//! call back into the bridge: its own flush returns at once and the running one delivers what
//! it queued. Recovery's returned input is the one caller that waits for its turn, because it
//! needs the listeners' verdict inline. A listener that panics is logged and skipped; the
//! others and the flushing thread (the driver, a command, recovery, drain) go on.

pub mod background;
mod catalogue;
mod commands;
mod concluding;
mod confirm;
mod denied;
mod done_fence;
mod driver;
mod end_plan;
mod ending;
mod error;
mod fetches;
mod flow;
mod flow_state;
mod flush;
mod gate;
pub mod host;
mod interrupt;
mod launch;
mod local;
mod opening;
mod owner;
mod pausing;
mod pending;
mod publish;
mod rebuilding;
mod recovery;
pub mod registry;
mod requests;
mod session;
mod start;
mod stopping;
pub mod team;
mod turns;

#[cfg(test)]
mod agent_end_contract_tests;
#[cfg(test)]
mod background_contract_tests;
#[cfg(test)]
mod before_turn_contract_tests;
#[cfg(test)]
mod closing_contract_tests;
#[cfg(test)]
mod end_within_contracts;
#[cfg(test)]
mod fake_host;
#[cfg(test)]
mod fixture_replay;
#[cfg(test)]
mod harness;
#[cfg(test)]
mod pending_contract_tests;
#[cfg(test)]
mod record_contract_tests;
#[cfg(test)]
mod rooms_contract_tests;
#[cfg(test)]
mod slash_contract_tests;
#[cfg(test)]
mod sort_capacity_contract_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_agent_end;
#[cfg(test)]
mod tests_background;
#[cfg(test)]
mod tests_background_more;
#[cfg(test)]
mod tests_background_prompt;
#[cfg(test)]
mod tests_before_turn;
#[cfg(test)]
mod tests_end;
#[cfg(test)]
mod tests_fetches;
#[cfg(test)]
mod tests_guards;
#[cfg(test)]
mod tests_late_records;
#[cfg(test)]
mod tests_lifecycle;
#[cfg(test)]
mod tests_match_key;
#[cfg(test)]
mod tests_opening;
#[cfg(test)]
mod tests_options;
#[cfg(test)]
mod tests_paste_enter;
#[cfg(test)]
mod tests_pending;
#[cfg(test)]
mod tests_permission;
#[cfg(test)]
mod tests_queue;
#[cfg(test)]
mod tests_rebuilding;
#[cfg(test)]
mod tests_recovery;
#[cfg(test)]
mod tests_rewake;
#[cfg(test)]
mod tests_rooms;
#[cfg(test)]
mod tests_slash;
#[cfg(test)]
mod tests_slash_more;
#[cfg(test)]
mod tests_stopping;
#[cfg(test)]
mod tests_team;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

pub use self::ending::TEARDOWN_FAILED;
pub use self::error::BridgeError;
pub use self::gate::TurnSlots;
use self::host::SessionHost;
pub use self::launch::{GuidanceFn, LaunchGuidance, StartRequest};
pub use self::opening::OPENING_NOT_SUBMITTED;
#[cfg(test)]
pub(crate) use self::recovery::take_unsaved;
pub use self::recovery::{input_unsaved, RecoveredSession, RecoveryReport};
use self::registry::{transcripts_of, Feeds};
use self::session::Inner;
use super::kind::SessionKind;
use super::model::{ChangedFile, ChatDelta, ChatSnapshot, SessionState};
use super::web_fetch::FetchPolicyCell;
use crate::planning::runtime::RuntimePaths;

/// The bridge's paths, programs and timings.
#[derive(Clone)]
pub struct BridgeConfig {
    pub project_root: PathBuf,
    pub runtime: RuntimePaths,
    pub loom_bin: PathBuf,
    pub claude_bin: PathBuf,
    pub home: PathBuf,
    /// Called at the moment the closing message is delivered.
    pub closing_message: Arc<dyn Fn() -> String + Send + Sync>,
    /// How long a pasted message waits for its `UserPromptSubmit` (10 s).
    pub delivery_timeout: Duration,
    /// How long a final write may take from the end request (600 s).
    pub final_write_bound: Duration,
    /// When an unanswered permission request is denied (3590 s).
    pub permission_deny_after: Duration,
    /// How often a session's process identity is checked (2 s).
    pub identity_interval: Duration,
    /// The driver's period (200 ms).
    pub tick: Duration,
    /// The project's fetch policy, read at each `WebFetch` request.
    pub fetch_policy: FetchPolicyCell,
    /// Crash recovery gives each recovered session the closing write before teardown (solo).
    pub closing_write_on_recovery: bool,
    /// A fetch permission card offers `Always allow <host>` (solo).
    pub standing_host_grants: bool,
}
/// What subscribers hear about sessions.
#[derive(Debug, Clone, PartialEq)]
pub enum BridgeEvent {
    Started {
        id: String,
        kind: SessionKind,
    },
    State {
        id: String,
        state: SessionState,
    },
    Waiting {
        session: String,
        waiting: bool,
    },
    TurnStarted {
        id: String,
        turn_id: String,
        delivery: Option<String>,
    },
    TurnEnded {
        id: String,
        turn_id: String,
        changed: Vec<ChangedFile>,
    },
    /// An agent's first end; it is sent once per agent id.
    SubagentStopped {
        id: String,
        agent_id: String,
    },
    /// The session's background tasks after they changed, in `started_at` order, then by id.
    Background {
        id: String,
        tasks: Vec<background::BackgroundTask>,
    },
    Team {
        id: String,
        teammates: Vec<team::TeammateStatus>,
    },
    /// Recovery found input the last server accepted and never saw confirmed: return it to
    /// the holder, never replay it.
    InputReturned {
        id: String,
        texts: Vec<String>,
    },
    Ended {
        id: String,
        kind: SessionKind,
        outcome: EndOutcome,
        /// Who asked for the end; `None` when nobody did (the process died, a `SessionEnd`, a
        /// session recovered at server start).
        cause: Option<EndCause>,
    },
}
/// How a session ended. A `Marker` end keeps the session's children and its directory until
/// `release_session`; every other end terminates the children and removes the directory,
/// except a failure, which keeps the directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndOutcome {
    Closed,
    Marker,
    TornDown,
    Failed(String),
}
/// How `end` ends a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndMode {
    /// Return the queue, deliver the closing message at the next idle, tear down after the
    /// following Stop, all within `final_write_bound`.
    FinalWrite,
    /// Deny what is pending and tear down now.
    Teardown,
}
/// Who asked for the end. `GraceExpired`, `Draining` and `Paused` deny every pending and new
/// permission request at once; `Holder`, `Caller` and `Agent` keep them answerable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndCause {
    Holder,
    GraceExpired,
    Draining,
    Caller,
    /// The authoring turn's final reply carries a valid `loom-done` fence.
    Agent,
    /// A pressure run is starting (`Bridge::pause_authoring`).
    Paused,
}
/// What `send` did with a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SendOutcome {
    Delivering { item_id: String },
    Queued { queue_id: String },
}
/// Turn boundaries recorded against the text store (plan 3); keys are `<session id>/<turn id>`.
pub trait TurnPins: Send + Sync {
    /// Flush live edits before pasting an opening or queued message, outside the bridge lock.
    fn before_turn(&self, _session_id: &str, _feature: Option<&str>) {}

    fn begin_turn(&self, turn: &str);
    /// The paths the turn changed, with their hash at the turn's start.
    fn end_turn(&self, turn: &str) -> Vec<(String, Option<String>)>;
}
/// A session's transcripts, for plan 10's cost reader.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Transcripts {
    pub main: Option<PathBuf>,
    pub subagents: Vec<(String, PathBuf)>,
}
type Listener<T> = Arc<dyn Fn(&T) + Send + Sync>;

type SessionListener = dyn Fn(&str, &ChatDelta) + Send + Sync;

/// The session bridge.
pub struct Bridge {
    config: BridgeConfig,
    host: Arc<dyn SessionHost>,
    pins: Option<Arc<dyn TurnPins>>,
    inner: Mutex<Inner>,
    listeners: Mutex<Vec<Listener<BridgeEvent>>>,
    chat_listeners: Mutex<Vec<Listener<ChatDelta>>>,
    session_listeners: Mutex<Vec<Arc<SessionListener>>>,
    flushing: AtomicBool,
    /// Orders `pending.json` writes; taken before the bridge lock, never inside it.
    pending_io: Mutex<()>,
}
impl Bridge {
    pub fn new(
        config: BridgeConfig,
        host: Arc<dyn SessionHost>,
        pins: Option<Arc<dyn TurnPins>>,
    ) -> Arc<Bridge> {
        Arc::new(Bridge {
            config,
            host,
            pins,
            inner: Mutex::new(Inner::new()),
            listeners: Mutex::default(),
            chat_listeners: Mutex::default(),
            session_listeners: Mutex::default(),
            flushing: AtomicBool::new(false),
            pending_io: Mutex::new(()),
        })
    }
    /// The driver thread: one tick every `config.tick` until `stop` is set.
    pub fn run(self: &Arc<Self>, stop: Arc<AtomicBool>) -> JoinHandle<()> {
        let bridge = Arc::clone(self);
        thread::spawn(move || {
            let mut feeds = Feeds::default();
            while !stop.load(Ordering::SeqCst) {
                if catch_unwind(AssertUnwindSafe(|| bridge.tick(&mut feeds))).is_err() {
                    tracing::error!("a session bridge tick panicked");
                }
                thread::sleep(bridge.config.tick);
            }
        })
    }
    /// Hear every event. A listener must return quickly and never wait on the bridge; one that
    /// panics misses only the event it panicked on.
    pub fn subscribe(&self, listener: Box<dyn Fn(&BridgeEvent) + Send + Sync>) {
        guard(&self.listeners).push(Arc::from(listener));
    }
    /// Hear every delta of the chat session. `Queue` deltas carry the queued texts: strip them
    /// for anyone but the holder.
    pub fn subscribe_chat(&self, listener: Box<dyn Fn(&ChatDelta) + Send + Sync>) {
        guard(&self.chat_listeners).push(Arc::from(listener));
    }
    pub fn chat_snapshot(&self, for_holder: bool) -> ChatSnapshot {
        let inner = self.lock();
        let current = inner.chat.as_ref().and_then(|id| inner.sessions.get(id));
        ChatSnapshot {
            session: current.map(|session| session.view()),
            turns: current.map(|session| session.turns()).unwrap_or_default(),
            queue: current
                .map(|session| session.queue_view(for_holder))
                .unwrap_or_default(),
            previous: inner.previous.clone(),
        }
    }
    /// The authoring or pressure session shown in the chat.
    pub fn chat_session_id(&self) -> Option<String> {
        self.lock().chat.clone()
    }
    /// The chat session is Starting, Working or Permission.
    pub fn turn_running(&self) -> bool {
        let inner = self.lock();
        let chat = inner.chat.as_ref().and_then(|id| inner.sessions.get(id));
        matches!(
            chat.map(|session| session.state()),
            Some(SessionState::Starting | SessionState::Working | SessionState::Permission)
        )
    }
    pub fn transcripts(&self, id: &str) -> Option<Transcripts> {
        let main = {
            let inner = self.lock();
            match inner.sessions.get(id) {
                Some(session) => session.transcript.clone(),
                None => inner.ended.iter().find(|(ended, _)| ended == id)?.1.clone(),
            }
        };
        Some(transcripts_of(main))
    }
    pub fn sessions(&self) -> Vec<(String, SessionKind, SessionState)> {
        let inner = self.lock();
        let sessions = inner.sessions.values();
        sessions
            .map(|session| (session.id.clone(), session.kind.clone(), session.state()))
            .collect()
    }
    fn lock(&self) -> MutexGuard<'_, Inner> {
        guard(&self.inner)
    }
}
/// Lock, recovering the data a panicking holder left: each step leaves it consistent.
fn guard<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
