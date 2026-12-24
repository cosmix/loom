//! What loom recorded about when each agent ran, gathered once per pass from
//! the evidence the scheduler already trusts: session records and their
//! processes, the subagent start and stop journals, and the native worker
//! journals.

use super::accumulate::StageAgents;
use super::discover::CODEX_PREFIX;
use super::discover_agy::AGY_PREFIX;
use crate::models::session::Session;
use crate::native_worker::index::{runs_in, InvocationRuns, StageRecords};
use crate::native_worker::model::{Ownership, Provider};
use crate::orchestrator::terminal::launch::{session_process_status, SessionProcessStatus};
use crate::subagent_lifecycle::claude_running::{
    first_stop_since, recently_active, stage_records, started_workers, unpaired_start_bound,
    StartedWorker,
};
use crate::subagent_lifecycle::LifecycleRecord;
use chrono::{DateTime, Duration, Utc};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// An agent's latest run as loom recorded it, in unix seconds. An agent with no
/// evidence, or with evidence too old to trust, has none of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RunEvidence {
    /// Started at `since`, no end recorded, and shown alive recently enough.
    Running { since: i64 },
    /// Over. `at` is `None` when the record gives no time.
    Ended { since: Option<i64>, at: Option<i64> },
}

/// Whether the session named by a record can still run agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SessionState {
    Open,
    /// The record says it ended.
    Ended,
    /// No end is recorded, but its process is gone.
    Gone,
}

fn session_state(work_root: &Path, session: &Session) -> SessionState {
    if session.status.is_terminal() {
        return SessionState::Ended;
    }
    match session_process_status(work_root, session) {
        SessionProcessStatus::Dead => SessionState::Gone,
        // Without a verdict on the process, the journals' own silence bounds decide.
        SessionProcessStatus::VerifiedAlive
        | SessionProcessStatus::Unverifiable
        | SessionProcessStatus::Missing => SessionState::Open,
    }
}

/// What the stage's start and stop journals say of one session's subagents.
struct Journals {
    /// The latest start by agent id.
    starts: HashMap<String, StartedWorker>,
    stops: Vec<LifecycleRecord>,
    silence_bound: Duration,
}

impl Journals {
    fn read(work_root: &Path, stage_id: &str, session_id: &str, parent: &str) -> Self {
        let starts: HashMap<_, _> = started_workers(work_root, stage_id, session_id)
            .into_iter()
            .filter(|worker| worker.parent_session_id == parent)
            .map(|worker| (worker.agent_id.clone(), worker))
            .collect();
        let (stops, silence_bound) = if starts.is_empty() {
            (Vec::new(), Duration::zero())
        } else {
            (
                stage_records(work_root, stage_id),
                unpaired_start_bound(work_root, stage_id),
            )
        };
        Self {
            starts,
            stops,
            silence_bound,
        }
    }
}

/// The evidence one session's records hold about its main agent and subagents.
pub(super) struct SessionRuns<'a> {
    work_root: &'a Path,
    stage_id: &'a str,
    session: &'a Session,
    /// The stem of the session's transcript.
    parent: String,
    state: SessionState,
    now: DateTime<Utc>,
    /// The stage's agents as the last pass left them.
    known: Option<&'a StageAgents>,
    /// Read for the first subagent that needs them.
    journals: Option<Journals>,
}

impl<'a> SessionRuns<'a> {
    /// The runs of `session`, whose transcript stem is `parent`, at `now`.
    pub(super) fn new(
        work_root: &'a Path,
        stage_id: &'a str,
        session: &'a Session,
        parent: &str,
        known: Option<&'a StageAgents>,
        now: i64,
    ) -> Self {
        Self {
            work_root,
            stage_id,
            session,
            parent: parent.to_owned(),
            state: session_state(work_root, session),
            now: DateTime::from_timestamp(now, 0).unwrap_or_default(),
            known,
            journals: None,
        }
    }

    /// Whether the session can run no more agents.
    pub(super) fn over(&self) -> bool {
        self.state != SessionState::Open
    }

    /// Only an end is known of a main agent: nothing tells one that waits on
    /// its workers from one that works, so its tokens decide while it is open.
    pub(super) fn main(&self) -> Option<RunEvidence> {
        (self.state == SessionState::Ended).then_some(RunEvidence::Ended {
            since: None,
            at: None,
        })
    }

    /// The run of subagent `agent_id`, whose transcript is `transcript`. A
    /// handback is not looked for here: `RunState::observe` asks for it after
    /// the pass has read the transcript.
    ///
    /// Once the session is over, its journals are read until a pass has saved
    /// what they say of the agent ([`RunState::settled`]), so the passes of a
    /// long plan do not read the journals of every session it ever had.
    ///
    /// [`RunState::settled`]: super::run_state::RunState::settled
    pub(super) fn subagent(&mut self, agent_id: &str, transcript: &Path) -> Option<RunEvidence> {
        let saved = self
            .known
            .and_then(|agents| agents.get(agent_id))
            .is_some_and(|agent| agent.runs.settled());
        if self.over() && saved {
            return self.main();
        }
        self.journalled(agent_id, transcript)
            .or_else(|| self.main())
    }

    /// The latest run the journals hold of `agent_id`: over at its stop, or
    /// running while the session is open and the agent not silent too long.
    fn journalled(&mut self, agent_id: &str, transcript: &Path) -> Option<RunEvidence> {
        let journals = self.journals.get_or_insert_with(|| {
            Journals::read(
                self.work_root,
                self.stage_id,
                &self.session.id,
                &self.parent,
            )
        });
        let mut worker = journals.starts.remove(agent_id)?;
        worker.transcript = Some(PathBuf::from(transcript));
        // A subagent cannot predate its session, whatever its start row says.
        let since = worker.started.max(self.session.created_at).timestamp();
        let stop = first_stop_since(&journals.stops, self.stage_id, &self.session.id, &worker);
        if let Some(stop) = stop {
            return Some(RunEvidence::Ended {
                since: Some(since),
                at: Some(stop.timestamp()),
            });
        }
        (self.state == SessionState::Open
            && recently_active(&worker, self.now, journals.silence_bound))
        .then_some(RunEvidence::Running { since })
    }
}

/// The runs of the stage's native workers and their children, by agent key.
/// `sessions` are every session record by id.
pub(super) fn native_runs(
    work_root: &Path,
    stage_id: &str,
    records: &StageRecords,
    sessions: &HashMap<&str, &Session>,
    now: i64,
) -> HashMap<String, RunEvidence> {
    let mut found = HashMap::new();
    for invocation in runs_in(records) {
        let prefix = match invocation.provider {
            Provider::Codex => CODEX_PREFIX,
            Provider::Agy => AGY_PREFIX,
        };
        let open = invocation.runs.iter().any(|run| run.ended_at.is_none())
            && invocation_open(work_root, stage_id, &invocation, sessions, now);
        for run in invocation.runs {
            let since = run.started_at.timestamp();
            let evidence = match run.ended_at {
                Some(at) => RunEvidence::Ended {
                    since: Some(since),
                    at: Some(at.timestamp()),
                },
                None if open => RunEvidence::Running { since },
                None => continue,
            };
            found
                .entry(format!("{prefix}{}", run.id))
                .or_insert(evidence);
        }
    }
    found
}

/// Whether an invocation without a terminal record can be taken as running:
/// its supervisor holds its processes, its owner session is not over, and its
/// journal moved within the bound a silent subagent gets.
fn invocation_open(
    work_root: &Path,
    stage_id: &str,
    invocation: &InvocationRuns,
    sessions: &HashMap<&str, &Session>,
    now: i64,
) -> bool {
    let owner_open = sessions
        .get(invocation.owner_session_id.as_str())
        .is_none_or(|owner| session_state(work_root, owner) == SessionState::Open);
    let silence = now.saturating_sub(invocation.last_progress_at.timestamp());
    invocation.ownership == Ownership::Held
        && owner_open
        && silence <= unpaired_start_bound(work_root, stage_id).num_seconds()
}
