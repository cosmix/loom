//! The conversation's moving parts behind the bridge's lock, grouped by what they drive:
//! deliveries, the turn, the end and permission requests.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::time::Instant;

use super::session::{Delivering, EndPlan, EventKey, Opening, Queued, Request};
use super::EndOutcome;
use crate::plan_session::model::ChangedFile;
use crate::plan_session::permission::Answer;

/// Deliveries, requests, turns, timers and the end of one session.
#[derive(Default)]
pub(super) struct Flow {
    pub(super) delivery: Delivery,
    pub(super) turn: TurnState,
    pub(super) ending: Ending,
    pub(super) requests: RequestBook,
    pub(super) counter: u64,
    pub(super) applied: HashSet<EventKey>,
    /// The background table changed since its last `Background` event (one per driver tick).
    pub(super) background_changed: bool,
    /// What `pending.json` holds; empty when it is absent. A recovered session starts empty, so
    /// its file keeps the texts recovery read until the directory goes.
    pub(super) pending_saved: Vec<String>,
}

/// What waits to be pasted into the pane and what was pasted and is not yet confirmed.
#[derive(Default)]
pub(super) struct Delivery {
    pub(super) opening: Option<Opening>,
    pub(super) queue: VecDeque<Queued>,
    pub(super) delivering: Option<Delivering>,
    /// Deliveries that timed out, latest last.
    pub(super) undelivered: Vec<Delivering>,
    /// Stopped pastes whose submit hook or user record may arrive after the initial Escape.
    pub(super) stopped_prompts: VecDeque<String>,
    /// Slash deliveries their `UserPromptSubmit` confirmed, waiting for their command record
    /// (the chip, or a fork skill's launch), oldest first.
    pub(super) awaiting_record: Vec<Delivering>,
    /// After a delivery timeout the queue waits for the next Stop or idle prompt.
    pub(super) paused: bool,
    /// After an Escape the queue waits for the interrupt's idle, at most until this instant.
    pub(super) quiet_until: Option<Instant>,
    /// The idle that ended an interrupted turn delivers nothing.
    pub(super) skip_delivery: bool,
    /// When the Enter that submits the last paste is due; `None` once it was claimed. No further
    /// paste goes out while it is set.
    pub(super) enter_due: Option<Instant>,
}

/// The current turn and what was asked of it.
#[derive(Default)]
pub(super) struct TurnState {
    /// The turn `TurnStarted` was published for and not yet ended.
    pub(super) id: Option<String>,
    /// That turn's `UserPromptSubmit` arrived (a turn opened by its records has not seen it).
    pub(super) prompted: bool,
    /// Confirmed by the prompt or a preceding user record, consumed when its turn starts.
    pub(super) confirmed: Option<String>,
    /// The open turn counts against the hosted cap (closing turns are exempt).
    pub(super) slot_required: bool,
    pub(super) confirmed_closing: bool,
    pub(super) press_pending: bool,
    /// Escape was pressed in this turn: no second press until it ends.
    pub(super) pressed: bool,
    pub(super) changed: HashMap<String, Vec<ChangedFile>>,
}

/// The requested end and how far it has come.
#[derive(Default)]
pub(super) struct Ending {
    pub(super) plan: Option<EndPlan>,
    pub(super) close_ready: Option<EndOutcome>,
    /// The final turn reached its Stop; background work may still hold the close gate.
    pub(super) closing_stopped: bool,
    /// The authoring turn a main Stop ended without a done fence in its text: the text can be
    /// read after the Stop. Cleared when it ends the chat or a newer turn begins.
    pub(super) stopped_turn: Option<String>,
}

/// The session's permission requests and the answers that govern them.
#[derive(Default)]
pub(super) struct RequestBook {
    pub(super) by_id: BTreeMap<String, Request>,
    /// A recovered session: the answers its spool's requests had at recovery.
    pub(super) recovered: Option<HashMap<String, Answer>>,
    /// The holder allowed this session's fetches from a card; never set by the session, never
    /// carried into another one (a recovered session starts without it).
    pub(super) fetch_grant: bool,
}
