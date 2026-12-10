//! One session's bookkeeping behind the bridge's lock: its record, state machine, mapper,
//! queue, permission requests and timers. `publish.rs` holds how a step publishes it.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::{atomic::AtomicBool, Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::Value;

use super::background::BackgroundTasks;
use super::commands::Out;
use super::flow_state::Flow;
use super::host::LaunchSpec;
use super::registry::SessionRecord;
use super::{team::TeamTracker, EndCause, EndMode, RecoveryReport};
use crate::plan_session::attachments::Attachment;
use crate::plan_session::commands::{CommandCell, CommandClass, CommandTable};
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::model::{
    Delivery, DenyReason, EndedChat, Failure, FetchView, Item, Origin, SessionState, SessionView,
};
use crate::plan_session::state::StateMachine;
use crate::plan_session::transcript::Mapper;

/// How long a background agent's transcript may stay quiet before its task reads stalled and
/// stops holding the session's close: the stage default of `loom subagents watch`.
const STALL_BUDGET: Duration = Duration::from_secs(600);
/// Sessions whose transcripts `transcripts()` still answers for after they ended.
pub(super) const ENDED_KEPT: usize = 32;

/// A callback parked until the startup recovery pass reports.
pub(super) type RecoveryWaiter = Box<dyn FnOnce(&RecoveryReport) + Send>;

pub(super) enum Recovery {
    NotRun,
    Running,
    Done(RecoveryReport),
}

/// Everything behind the bridge's lock.
pub(super) struct Inner {
    pub(super) rooms: Option<super::gate::RoomsMode>,
    pub(super) sessions: BTreeMap<String, Session>,
    pub(super) chat: Option<String>,
    pub(super) previous: Option<EndedChat>,
    pub(super) outbox: Vec<Out>,
    pub(super) recovery: Recovery,
    pub(super) waiting: Vec<RecoveryWaiter>,
    pub(super) stopping: bool,
    /// Turns that ended whose pins are not ended yet.
    pub(super) pins_ending: usize,
    /// `(id, main transcript)` of the latest ended sessions.
    pub(super) ended: VecDeque<(String, Option<PathBuf>)>,
    pub(super) stall_budget: Duration,
    /// Set by `Bridge::pause_authoring`: an `Authoring` start is refused with this reason.
    pub(super) authoring_pause: Option<&'static str>,
    /// Sessions crash recovery tears down without a closing write (`skip_closing_write`).
    pub(super) skip_closing: BTreeSet<String>,
}

impl Inner {
    pub(super) fn new() -> Self {
        Inner {
            authoring_pause: None,
            skip_closing: BTreeSet::new(),
            rooms: None,
            sessions: BTreeMap::new(),
            chat: None,
            previous: None,
            outbox: Vec::new(),
            recovery: Recovery::NotRun,
            waiting: Vec::new(),
            stopping: false,
            pins_ending: 0,
            ended: VecDeque::new(),
            stall_budget: STALL_BUDGET,
        }
    }
}

/// Where a session is in its life, as the bridge drives it.
pub(super) enum Phase {
    /// `start_session` reserved it and runs the guidance.
    Preparing,
    /// Waiting for the driver to launch it.
    Spawning(Box<LaunchSpec>),
    /// The driver is launching it.
    Launching,
    Live,
    /// A teardown claimed it.
    TearingDown,
    /// Marker end: children and directory kept until `release_session`.
    AwaitRelease,
    /// Failed; its directory stays until the next start clears it.
    Leftover,
    /// Failed teardown: record and directory kept, teardown retried while the process lives.
    TeardownFailed,
}

pub(super) struct Shown {
    pub(super) state: SessionState,
    pub(super) since: String,
    pub(super) working_since: Option<String>,
    pub(super) view: Option<SessionView>,
}

pub(super) struct Opening {
    pub(super) text: String,
    pub(super) origin: Option<Origin>,
    /// The typed part (attachment block included), sanitised: `text` ends with it after a blank
    /// line, and the delivery shows the guidance before it and the typed text as two items.
    pub(super) typed: Option<String>,
}

pub(super) struct Queued {
    pub(super) id: String,
    /// The sanitised text as it will be pasted.
    pub(super) text: String,
    /// The user's text without the attachment block.
    pub(super) user_text: String,
    pub(super) attachments: Vec<Attachment>,
}

#[derive(Default)]
pub(super) struct PasteControl {
    pub(super) cancelled: AtomicBool,
    pub(super) in_progress: Mutex<()>,
}

pub(super) struct Delivering {
    pub(super) control: Arc<PasteControl>,
    pub(super) reached_pane: bool,
    /// The id returned by send (a queued item keeps its queue id).
    pub(super) send_id: Option<String>,
    /// Every sent item of the delivery: one, or the guidance and the typed text of an opening.
    pub(super) item_ids: Vec<String>,
    pub(super) text: String,
    /// The match key ([`match_key`](crate::plan_session::input::match_key)) of the user text a transcript record of this delivery carries.
    pub(super) match_text: String,
    /// Set when the driver claims the paste, before pre-turn pins and pane I/O.
    pub(super) sent_at: Option<Instant>,
    pub(super) closing: bool,
    /// `Some(n)`: the opening, Enter pressed again `n` times. Its failed paste fails the session.
    pub(super) opening: Option<u8>,
    /// A message the user sent starting with `/`: the command it names.
    pub(super) slash: Option<Slash>,
    /// A local command (`/context`, `/compact`, a name Claude Code does not know, a fork skill
    /// once it launched): it holds the delivering slot until it settles.
    pub(super) local: Option<LocalSettle>,
}

/// The command a slash message names, classed by the session's table when it was taken for
/// delivery.
pub(super) struct Slash {
    /// The canonical name (an alias resolved), without the slash.
    pub(super) name: String,
    /// The name as typed.
    pub(super) typed: String,
    /// The arguments, trimmed.
    pub(super) args: String,
    pub(super) class: CommandClass,
}

/// A local delivery on its way to settling: `COMPACT_SETTLE` after its last command or output
/// record, or at once on newer main-turn evidence.
pub(super) struct LocalSettle {
    /// The delivery's sent item.
    pub(super) delivery_id: String,
    /// Its confirming record arrived.
    pub(super) confirmed_at: Option<Instant>,
    /// Its last command or output record; a `/compact` counts from its boundary or its first
    /// output record, whichever comes first (a failed compaction writes output and no boundary).
    pub(super) last_record: Option<Instant>,
    /// Its own `UserPromptSubmit` set busy (a fork skill): the settle is an idle.
    pub(super) busy: bool,
}

pub(super) struct Request {
    pub(super) tool: String,
    pub(super) input: Value,
    pub(super) expires_at: DateTime<Utc>,
    /// The `tool_use_id` of the pending tool call this request is bound to.
    pub(super) tool_use: Option<String>,
    pub(super) open: bool,
    /// A `WebFetch` request's URL, and the standing rule that answered it.
    pub(super) fetch: Option<FetchView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Closing {
    /// No closing message (summary, pressure or agent-ended authoring sessions).
    Skip,
    NotSent,
    Sent,
    Confirmed,
}

pub(super) struct EndPlan {
    pub(super) mode: EndMode,
    pub(super) requested_at: Instant,
    pub(super) closing: Closing,
    /// Deny every request at once while ending, with this reason and message.
    pub(super) deny_new: Option<(DenyReason, &'static str)>,
    /// The reason teardown denies what is still pending.
    pub(super) reason: DenyReason,
    /// The final write's own bound, when the end set one (`Bridge::end_within`); else the
    /// configured `final_write_bound` applies.
    pub(super) bound: Option<Duration>,
    /// Who asked for the end, reported on `BridgeEvent::Ended`.
    pub(super) cause: EndCause,
}

/// `received_at`, event, request id and a hash of the payload of an applied spool event.
pub(super) type EventKey = (DateTime<Utc>, String, Option<String>, u64);

pub(super) struct Session {
    pub(super) id: String,
    pub(super) kind: SessionKind,
    pub(super) dir: SessionDir,
    pub(super) phase: Phase,
    pub(super) record: SessionRecord,
    pub(super) record_dirty: bool,
    pub(super) machine: StateMachine,
    pub(super) mapper: Mapper,
    pub(super) name: String,
    pub(super) model: String,
    pub(super) offer: Option<String>,
    pub(super) failure: Option<Failure>,
    /// Overrides the machine's state (a failed teardown is Failed, not Ended).
    pub(super) forced: Option<SessionState>,
    pub(super) shown: Shown,
    pub(super) transcript: Option<PathBuf>,
    pub(super) token_paths: Vec<PathBuf>,
    pub(super) team: Option<TeamTracker>,
    /// The session's background agents and shells.
    pub(super) background: BackgroundTasks,
    /// The session's command table, swapped whole by the catalogue owner. Lock order: the
    /// bridge's lock, then this one; never the other way round.
    pub(super) command_cell: CommandCell,
    /// What the session was launched with, kept from the launch on.
    pub(super) spec: Option<Box<LaunchSpec>>,
    pub(super) next_identity: Instant,
    pub(super) flow: Flow,
}

impl Session {
    pub(super) fn new(record: SessionRecord, dir: SessionDir, project_root: PathBuf) -> Self {
        Session {
            id: record.id.clone(),
            kind: record.kind.clone(),
            dir,
            phase: Phase::Preparing,
            record_dirty: false,
            machine: StateMachine::new(),
            mapper: Mapper::new(project_root),
            name: String::new(),
            model: String::new(),
            offer: None,
            failure: None,
            forced: None,
            shown: Shown {
                state: SessionState::Starting,
                since: record.started_at.clone(),
                working_since: None,
                view: None,
            },
            transcript: None,
            token_paths: Vec::new(),
            team: None,
            background: BackgroundTasks::default(),
            command_cell: Arc::new(RwLock::new(Arc::new(CommandTable::loading()))),
            spec: None,
            next_identity: Instant::now(),
            flow: Flow::default(),
            record,
        }
    }

    pub(super) fn state(&self) -> SessionState {
        self.forced.unwrap_or_else(|| self.machine.state())
    }

    pub(super) fn socket(&self) -> &str {
        &self.record.socket
    }

    pub(super) fn target(&self) -> &str {
        &self.record.tmux_session
    }

    /// Not yet ended: it counts for the one-chat rule and can still be ended.
    pub(super) fn active(&self) -> bool {
        matches!(
            self.phase,
            Phase::Preparing
                | Phase::Spawning(_)
                | Phase::Launching
                | Phase::Live
                | Phase::TearingDown
        )
    }

    pub(super) fn next_id(&mut self, prefix: &str) -> String {
        self.flow.counter += 1;
        format!("{prefix}{}", self.flow.counter)
    }

    /// Whether the user sent this session a message of their own: a user item with no
    /// generated origin that is not `Delivery::Undelivered` (`Sent` is set when the item is
    /// created, before the paste reaches the terminal). An offer chat the user never wrote in has
    /// only the offer's opening, so it has nothing to write into the documents at its end.
    pub(super) fn user_wrote(&self) -> bool {
        self.mapper
            .turns()
            .iter()
            .flat_map(|turn| &turn.items)
            .any(|item| {
                matches!(
                    item,
                    Item::User { origin: None, delivery, .. } if *delivery != Delivery::Undelivered
                )
            })
    }
}

pub(super) fn stamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Millis, true)
}

/// `at + wait`, saturating.
pub(super) fn later(at: DateTime<Utc>, wait: Duration) -> DateTime<Utc> {
    chrono::Duration::from_std(wait)
        .ok()
        .and_then(|wait| at.checked_add_signed(wait))
        .unwrap_or(DateTime::<Utc>::MAX_UTC)
}
