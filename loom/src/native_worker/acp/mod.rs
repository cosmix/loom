//! The pure reducer that drives one agy worker over the Agent Client Protocol
//! (`agy acp`). It speaks the same `Input` and `Action` vocabulary as the Codex
//! `Machine`, so the supervisor loop can run either, and performs no I/O.
//!
//! Startup is initialize, session/new, session/set_model, then the task's
//! session/prompt. Every prompt loom sends is a slot (`prompts.rs`); answers
//! and the rules that end the run live in `answers.rs`; cancel, the deadline
//! and its hand-off prompt in `close.rs`.

use std::path::PathBuf;

use serde_json::Value;

use super::machine::messages::MessageBook;
use super::machine::{bounded_method, Action, Input, STARTUP_DEADLINE_SECS};
use super::model::{NativeEvent, Outcome};
use super::protocol::correlate::Correlator;
use super::protocol::frame::{Incoming, RpcError};
use close::Handoff;
use prompts::{Held, Slot, SlotKind};
use report::Report;

mod answers;
mod children;
mod close;
mod prompts;
mod report;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_limits;
#[cfg(test)]
mod tests_steer;
#[cfg(test)]
mod tests_usage;
mod wire;

pub use prompts::MAX_PROMPTS_IN_FLIGHT;
pub use report::MAX_ACP_TEXT_BYTES;

#[derive(Debug, Clone)]
pub struct AcpConfig {
    pub cwd: PathBuf,
    /// The model family, e.g. "gemini-helium".
    pub model: String,
    /// The effort, e.g. "high"; agy's model id is `<model>-<effort>`.
    pub effort: String,
    /// The whole first prompt, built by the supervisor.
    pub task_text: String,
    pub client_version: String,
    pub subagents: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    AwaitInit,
    AwaitSession,
    AwaitModel,
    Running,
    Finished,
}

/// What an outstanding request loom sent was for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Request {
    Initialize,
    SessionNew,
    SetModel,
    Prompt,
}

struct Closed {
    outcome: Outcome,
    reason: String,
}

/// How the run ends: the report to store first, then the teardown.
struct Decision {
    report: Option<Report>,
    outcome: Outcome,
    reason: String,
}

impl Decision {
    fn plain(outcome: Outcome, reason: impl Into<String>) -> Self {
        Self {
            report: None,
            outcome,
            reason: reason.into(),
        }
    }
}

pub struct AcpMachine {
    config: AcpConfig,
    phase: Phase,
    correlator: Correlator<Request>,
    /// Empty until session/new answers; `Phase::Running` implies it is set.
    session_id: String,
    /// Prompts sent and not yet answered, oldest first.
    slots: Vec<Slot>,
    /// The latest prompt that answered while a newer one was outstanding.
    held: Option<Held>,
    /// A finish taken by the newest answer while older prompts were still
    /// outstanding; applied when the last of them answers or the grace ends.
    decision: Option<Decision>,
    closed: Option<Closed>,
    cancel_sent: bool,
    handoff: Handoff,
    messages: MessageBook,
    children: children::Children,
}

impl AcpMachine {
    pub fn new(config: AcpConfig) -> Self {
        Self {
            config,
            phase: Phase::New,
            correlator: Correlator::new(),
            session_id: String::new(),
            slots: Vec::new(),
            held: None,
            decision: None,
            closed: None,
            cancel_sent: false,
            handoff: Handoff::Idle,
            messages: MessageBook::default(),
            children: Default::default(),
        }
    }

    pub fn step(&mut self, input: Input) -> Vec<Action> {
        if self.is_finished() {
            return Vec::new();
        }
        match input {
            Input::Start => self.on_start(),
            Input::Frame(frame) => self.on_frame(frame),
            Input::Control(message) => self.on_control(message),
            Input::Cancel { reason } => self.on_cancel(reason),
            Input::Deadline => self.on_deadline(),
            Input::StartupDeadline => self.on_startup_deadline(),
            Input::GraceElapsed => self.on_grace(),
            Input::HandoffElapsed => self.on_handoff_elapsed(),
            Input::TransportClosed => self.on_transport_closed(),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// The largest number of text bytes any one buffer holds.
    #[cfg(test)]
    pub(crate) fn retained_text_bytes(&self) -> usize {
        let held = self.held.iter().map(|held| held.text.retained_bytes());
        let slots = self.slots.iter().map(|slot| slot.text.retained_bytes());
        held.chain(slots).max().unwrap_or(0)
    }

    fn request(&mut self, request: Request, build: impl FnOnce(u64) -> Value) -> Action {
        let id = self.correlator.register(request);
        Action::Send(build(id))
    }

    fn finish(&mut self, outcome: Outcome, reason: impl Into<String>) -> Vec<Action> {
        if self.is_finished() {
            return Vec::new();
        }
        self.phase = Phase::Finished;
        let mut actions = self.messages.settle();
        actions.push(Action::Teardown {
            outcome,
            reason: reason.into(),
        });
        actions
    }

    fn finish_with(&mut self, decision: Decision) -> Vec<Action> {
        let mut actions: Vec<Action> = decision
            .report
            .map(|report| Action::StoreReport {
                text: report.text,
                complete: report.complete,
            })
            .into_iter()
            .collect();
        actions.extend(self.finish(decision.outcome, decision.reason));
        actions
    }

    /// A decision that keeps a closing worker's outcome and reason.
    fn end_decision(&self, outcome: Outcome, reason: impl Into<String>) -> Decision {
        match &self.closed {
            Some(closed) => Decision::plain(closed.outcome, closed.reason.clone()),
            None => Decision::plain(outcome, reason),
        }
    }

    fn end(&mut self, outcome: Outcome, reason: impl Into<String>) -> Vec<Action> {
        let decision = self.end_decision(outcome, reason);
        self.finish_with(decision)
    }

    fn on_start(&mut self) -> Vec<Action> {
        if self.phase != Phase::New {
            return Vec::new();
        }
        self.phase = Phase::AwaitInit;
        let version = self.config.client_version.clone();
        let subagents = self.config.subagents;
        vec![
            Action::ArmStartupDeadline,
            self.request(Request::Initialize, |id| {
                wire::initialize(id, &version, subagents)
            }),
        ]
    }

    fn on_frame(&mut self, frame: Incoming) -> Vec<Action> {
        match frame {
            Incoming::Response { id, result } => match self.correlator.resolve(id) {
                Some(request) => self.on_response(id, request, result),
                None => Vec::new(),
            },
            Incoming::Notification { method, params } => {
                // `on_notification` (`acp/prompts.rs`) returns the usage-snapshot actions.
                let mut actions = self.on_notification(&method, &params);
                // Child sessions and per-call usage on this worker's stream (NS5, NS7, NS8).
                // The flag: usage snapshots of the turn are journaled already.
                let turn = self
                    .slots
                    .first()
                    .map(|slot| (slot.turn_id.clone(), !slot.usage.is_zero()));
                let lane = (self.config.model.clone(), self.config.effort.clone());
                actions.extend(
                    self.children.on_notification(
                        &self.session_id,
                        turn.as_ref()
                            .map(|(id, snapshots)| (id.as_str(), *snapshots)),
                        (&lane.0, &lane.1),
                        &method,
                        &params,
                        no_throttle_marker,
                    ),
                );
                actions
            }
            Incoming::ServerRequest { id, method, params } => vec![
                Action::Send(wire::server_reply(&id, &method, &params)),
                Action::Persist(NativeEvent::ServerRequestRefused {
                    method: bounded_method(method),
                }),
            ],
        }
    }

    fn on_response(
        &mut self,
        id: u64,
        request: Request,
        result: Result<Value, RpcError>,
    ) -> Vec<Action> {
        match request {
            Request::Initialize => self.on_initialize(result),
            Request::SessionNew => self.on_session_new(result),
            Request::SetModel => self.on_set_model(result),
            Request::Prompt => self.on_prompt_answer(id, result),
        }
    }

    fn startup_failed(&mut self, method: &str, error: RpcError) -> Vec<Action> {
        self.end(
            Outcome::Failed,
            format!("{method} failed: {}", error.message),
        )
    }

    fn on_initialize(&mut self, result: Result<Value, RpcError>) -> Vec<Action> {
        if let Err(error) = result {
            return self.startup_failed("initialize", error);
        }
        if self.closed.is_some() {
            return self.end(Outcome::Cancelled, "worker is closing");
        }
        self.phase = Phase::AwaitSession;
        let cwd = self.config.cwd.clone();
        vec![self.request(Request::SessionNew, |id| wire::session_new(id, &cwd))]
    }

    fn on_session_new(&mut self, result: Result<Value, RpcError>) -> Vec<Action> {
        let value = match result {
            Ok(value) => value,
            Err(error) => return self.startup_failed("session/new", error),
        };
        let Some(session_id) = wire::session_id(&value) else {
            return self.end(Outcome::Failed, "session/new response missing sessionId");
        };
        self.session_id = session_id.clone();
        let mut actions = vec![Action::Persist(NativeEvent::ThreadStarted {
            thread_id: session_id.clone(),
        })];
        if self.closed.is_some() {
            actions.extend(self.end(Outcome::Cancelled, "worker is closing"));
            return actions;
        }
        self.phase = Phase::AwaitModel;
        let model_id = format!("{}-{}", self.config.model, self.config.effort);
        actions.push(self.request(Request::SetModel, |id| {
            wire::set_model(id, &session_id, &model_id)
        }));
        actions
    }

    fn on_set_model(&mut self, result: Result<Value, RpcError>) -> Vec<Action> {
        if let Err(error) = result {
            return self.startup_failed("session/set_model", error);
        }
        if self.closed.is_some() {
            return self.end(Outcome::Cancelled, "worker is closing");
        }
        self.phase = Phase::Running;
        let task_text = self.config.task_text.clone();
        let (_, mut actions) = self.send_prompt(SlotKind::Task, &[task_text]);
        actions.push(Action::ArmDeadline);
        actions
    }

    fn on_startup_deadline(&mut self) -> Vec<Action> {
        if !matches!(
            self.phase,
            Phase::AwaitInit | Phase::AwaitSession | Phase::AwaitModel
        ) {
            return Vec::new();
        }
        self.end(
            Outcome::TimedOut,
            format!(
                "startup deadline ({STARTUP_DEADLINE_SECS} s) passed before the agy session started"
            ),
        )
    }
}

/// The marker table's stand-in for the children modules.
/// Inert: no marker table until replaced by stage throttle-signals.
fn no_throttle_marker(_code: Option<&str>, _text: &str) -> bool {
    false
}

#[cfg(test)]
mod throttle_contract_tests;

#[cfg(test)]
mod wire_contract_tests;

#[cfg(test)]
mod children_contract_tests;
