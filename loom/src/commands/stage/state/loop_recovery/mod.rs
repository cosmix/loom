//! Fail-closed retirement for the manual stage reset command.

use anyhow::{Context, Result};
use chrono::Utc;
use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use crate::fs::session_files::{load_session_exact, mark_session_terminal_reason};
use crate::fs::stage_store::{load_stage, update_stage};
use crate::host_verify::results;
use crate::models::session::{Session, SessionExitReason, SessionStatus, SessionType};
use crate::orchestrator::adjudication::{
    close_open_disputes_except_locked, lock_stage_dispute_dir,
};
use crate::orchestrator::session_registry::{
    identityless_record_is_dead, in_progress_sessions_for_stage, Admission,
};
use crate::orchestrator::terminal::launch::{session_process_status, SessionProcessStatus};
use crate::orchestrator::terminal::TmuxBackend;
use crate::orchestrator::DEFAULT_KILL_CONFIRM_TIMEOUT;

use super::{apply_reset, live_agent_refusal, live_agents_for, LiveAgent};

/// A killed agent gets the daemon's window (`DEFAULT_KILL_CONFIRM_TIMEOUT`) to
/// exit before the reset is refused. A loom-started `claude` session took
/// 1.7s to 2.2s to exit after the kill on macOS, so 6s is about 2.7 times the
/// slowest measured exit; the reset command and the daemon use the same value.
const CONFIRM_INTERVAL: Duration = Duration::from_millis(50);
const CONFIRM_ATTEMPTS: usize =
    (DEFAULT_KILL_CONFIRM_TIMEOUT.as_millis() / CONFIRM_INTERVAL.as_millis()) as usize + 1;

pub(super) trait ResetRuntime {
    fn kill(&self, work_dir: &Path, agents: &[LiveAgent]);
    /// Whether `agent` has no identity to confirm its death by, and a process
    /// may still run for it. Asked under the stage's admission lock.
    fn identity_missing(&self, work_dir: &Path, agent: &LiveAgent) -> bool;
    fn is_alive(&self, work_dir: &Path, agent: &LiveAgent) -> Result<bool>;
    fn wait(&self);
    #[cfg(test)]
    fn after_scan(&self, _work_dir: &Path, _stage_id: &str) {}
}

pub(super) struct OsRuntime {
    backend: TmuxBackend,
}

impl OsRuntime {
    pub(super) fn new(work_dir: &Path) -> Self {
        Self {
            backend: TmuxBackend::new(work_dir.to_path_buf()),
        }
    }
}

impl ResetRuntime for OsRuntime {
    fn kill(&self, work_dir: &Path, agents: &[LiveAgent]) {
        super::kill_live_agents(work_dir, agents);
    }

    fn identity_missing(&self, work_dir: &Path, agent: &LiveAgent) -> bool {
        let session = agent_session(agent);
        session_process_status(work_dir, &session) == SessionProcessStatus::Missing
            && !identityless_record_is_dead(work_dir, &session, Admission::Held, Utc::now())
    }

    fn is_alive(&self, _work_dir: &Path, agent: &LiveAgent) -> Result<bool> {
        self.backend.is_session_alive(&agent_session(agent))
    }

    fn wait(&self) {
        std::thread::sleep(CONFIRM_INTERVAL);
    }
}

#[cfg(test)]
pub(super) fn reset_with(
    work_dir: &Path,
    stage_id: &str,
    hard: bool,
    kill_session: bool,
    runtime: &impl ResetRuntime,
) -> Result<()> {
    let _admission = crate::fs::stage_admission::lock(work_dir, stage_id)?;
    reset_under_admission(work_dir, stage_id, hard, kill_session, runtime)
}

/// Reset and cancel only the job observed under the stage admission lock.
pub(super) fn reset_and_cancel(
    work_dir: &Path,
    stage_id: &str,
    hard: bool,
    kill_session: bool,
    runtime: &impl ResetRuntime,
) -> Result<()> {
    let _admission = crate::fs::stage_admission::lock(work_dir, stage_id)?;
    let job_ids = observed_host_jobs(work_dir, stage_id)?;
    reset_under_admission(work_dir, stage_id, hard, kill_session, runtime)?;
    for id in job_ids {
        if let Err(error) =
            crate::host_verify::submit::cancel_if_id(work_dir, stage_id, &id, "stage reset")
        {
            eprintln!("Warning: could not cancel the host job of stage '{stage_id}': {error:#}");
        }
    }
    results::forget(work_dir, stage_id)
        .context("cannot drop the recorded gate results of the stage")?;
    crate::unit_claims::forget(work_dir, stage_id)
        .context("cannot drop the unit claims of the stage")?;
    crate::units::queue::discard(work_dir, stage_id)
        .context("cannot drop the unit queue of the stage")?;
    Ok(())
}

/// The runner may promote the waiting job while reset retires agents. Observe
/// both slots together, then cancel by identity so later replacements survive.
fn observed_host_jobs(work_dir: &Path, stage_id: &str) -> Result<Vec<String>> {
    use crate::host_verify::store;
    let _lock = store::lock_stage(work_dir, stage_id)?;
    Ok([
        store::load_current(work_dir, stage_id)?,
        store::load_pending(work_dir, stage_id)?,
    ]
    .into_iter()
    .flatten()
    .filter(|record| !record.state.is_terminal())
    .map(|record| record.id)
    .collect())
}

pub(super) fn reset_under_admission(
    work_dir: &Path,
    stage_id: &str,
    hard: bool,
    kill_session: bool,
    runtime: &impl ResetRuntime,
) -> Result<()> {
    let stage = load_stage(stage_id, work_dir)?;
    crate::native_worker::gate::ensure_no_native_workers(work_dir, stage_id)?;
    if !kill_session {
        let live = live_agents_for(work_dir, stage_id)?;
        if !live.is_empty() {
            return Err(live_agent_refusal(stage_id, &live));
        }
        retire_identityless_records(work_dir, stage_id)?;
    } else {
        let targets = retirement_targets(work_dir, stage_id, stage.session.as_deref())?;
        if targets.is_empty() {
            eprintln!("Note: Stage '{stage_id}' has no live agent to kill");
        } else {
            retire_targets(work_dir, stage_id, &targets, runtime)?;
        }
    }

    #[cfg(test)]
    runtime.after_scan(work_dir, stage_id);

    eprintln!(
        "Warning: Bypassing state machine to reset stage to initial state (was: {:?})",
        stage.status
    );
    // Read outside the stage lock: verdict apply takes the plan-versions lock
    // before the stage lock.
    let amendments = crate::plan::amendment::verdicts_charged(work_dir, stage_id)?;
    let _lifecycle = lock_stage_dispute_dir(&work_dir.join("disputes").join(stage_id))?;
    update_stage(stage_id, work_dir, |current| {
        apply_reset(current, amendments);
        Ok(())
    })?;
    close_open_disputes_except_locked(work_dir, stage_id, None)?;
    let mode = if hard { "hard" } else { "soft" };
    println!("Stage '{stage_id}' reset to pending ({mode} reset)");
    Ok(())
}

/// Close what the scan above found no process behind, so the next attempt's
/// inventory is not left with a record no one will ever finish.
fn retire_identityless_records(work_dir: &Path, stage_id: &str) -> Result<()> {
    for session in in_progress_sessions_for_stage(work_dir, stage_id)? {
        if session.session_type != SessionType::Adjudication
            && session_process_status(work_dir, &session) == SessionProcessStatus::Missing
        {
            record_operator_stop(work_dir, &session)?;
        }
    }
    Ok(())
}

/// Record the stop of `session`. One with no PID identity gets the operator
/// told: an agent started by hand for it is beyond what loom can stop.
fn record_operator_stop(work_dir: &Path, session: &Session) -> Result<()> {
    if session_process_status(work_dir, session) == SessionProcessStatus::Missing {
        eprintln!(
            "Note: Session '{}' never reported a PID. If you started it by hand, stop it \
             yourself: loom cannot.",
            session.id
        );
    }
    mark_session_terminal_reason(
        work_dir,
        &session.id,
        SessionStatus::ContextExhausted,
        SessionExitReason::OperatorStop,
    )
    .with_context(|| format!("recording operator stop for session '{}'", session.id))?;
    Ok(())
}

fn retirement_targets(
    work_dir: &Path,
    stage_id: &str,
    assigned_id: Option<&str>,
) -> Result<Vec<LiveAgent>> {
    let sessions = in_progress_sessions_for_stage(work_dir, stage_id)
        .with_context(|| format!("discovering sessions attached to stage '{stage_id}'"))?;
    let mut targets: Vec<LiveAgent> = sessions
        .into_iter()
        .filter(|session| session.session_type != SessionType::Adjudication)
        .map(LiveAgent::Known)
        .collect();
    include_assigned(work_dir, stage_id, assigned_id, &mut targets)?;
    let known: HashSet<String> = targets
        .iter()
        .map(|target| target.session_id().to_string())
        .collect();
    targets.extend(
        crate::orchestrator::session_registry::orphan_evidence(work_dir)
            .into_iter()
            .filter(|item| item.stage_id == stage_id && !known.contains(&item.session_id))
            .map(LiveAgent::Orphan),
    );
    Ok(targets)
}

fn include_assigned(
    work_dir: &Path,
    stage_id: &str,
    assigned_id: Option<&str>,
    targets: &mut Vec<LiveAgent>,
) -> Result<()> {
    let Some(id) = assigned_id else { return Ok(()) };
    if targets.iter().any(|target| target.session_id() == id) {
        return Ok(());
    }
    let assigned = load_session_exact(work_dir, id)?
        .with_context(|| format!("stage '{stage_id}' assigns missing session record '{id}'"))?;
    anyhow::ensure!(
        assigned.stage_id.as_deref() == Some(stage_id),
        "assigned session '{}' belongs to {:?}, not stage '{stage_id}'",
        assigned.id,
        assigned.stage_id
    );
    if !assigned.status.is_terminal() && assigned.session_type != SessionType::Adjudication {
        targets.push(LiveAgent::Known(assigned));
    }
    Ok(())
}

fn retire_targets(
    work_dir: &Path,
    stage_id: &str,
    targets: &[LiveAgent],
    runtime: &impl ResetRuntime,
) -> Result<()> {
    let missing: HashSet<String> = targets
        .iter()
        .filter(|target| runtime.identity_missing(work_dir, target))
        .map(|target| target.session_id().to_string())
        .collect();
    runtime.kill(work_dir, targets);
    confirm_all_gone(work_dir, stage_id, targets, &missing, runtime)?;
    for target in targets {
        if let LiveAgent::Known(session) = target {
            record_operator_stop(work_dir, session)?;
        }
    }
    Ok(())
}

fn confirm_all_gone(
    work_dir: &Path,
    stage_id: &str,
    targets: &[LiveAgent],
    missing: &HashSet<String>,
    runtime: &impl ResetRuntime,
) -> Result<()> {
    let mut pending: Vec<&LiveAgent> = targets.iter().collect();
    let mut failures = Vec::new();
    for attempt in 0..CONFIRM_ATTEMPTS {
        pending.retain(|target| match runtime.is_alive(work_dir, target) {
            Ok(_) if missing.contains(target.session_id()) => false,
            Ok(alive) => alive,
            Err(error) => {
                failures.push(format!("{} (probe error: {error:#})", target.session_id()));
                false
            }
        });
        if pending.is_empty() || !failures.is_empty() {
            break;
        }
        if attempt + 1 < CONFIRM_ATTEMPTS {
            runtime.wait();
        }
    }
    failures.extend(
        missing
            .iter()
            .map(|id| format!("{id} (PID identity unknown)")),
    );
    failures.extend(
        pending
            .iter()
            .map(|target| format!("{} (still alive)", target.session_id())),
    );
    anyhow::ensure!(
        failures.is_empty(),
        "Stage '{stage_id}' reset refused because retirement was not confirmed for: {}",
        failures.join(", ")
    );
    Ok(())
}

fn agent_session(agent: &LiveAgent) -> Session {
    match agent {
        LiveAgent::Known(session) => session.clone(),
        LiveAgent::Orphan(evidence) => {
            let mut session = Session::new();
            session.id = evidence.session_id.clone();
            session.stage_id = Some(evidence.stage_id.clone());
            session.tracking_key = evidence.tracking_key.clone();
            session.session_type = evidence.session_type;
            session.pid = Some(evidence.pid);
            session
        }
    }
}

#[cfg(test)]
#[path = "identityless_tests.rs"]
mod identityless_tests;

#[cfg(test)]
mod native_gate_tests {
    use super::*;
    use crate::fs::stage_store::create_stage;
    use crate::models::stage::{Stage, StageStatus};

    struct Runtime;
    impl ResetRuntime for Runtime {
        fn kill(&self, _: &Path, _: &[LiveAgent]) {}
        fn identity_missing(&self, _: &Path, _: &LiveAgent) -> bool {
            false
        }
        fn is_alive(&self, _: &Path, _: &LiveAgent) -> Result<bool> {
            Ok(false)
        }
        fn wait(&self) {}
    }

    #[test]
    fn reset_refuses_active_worker_even_with_kill_session() {
        let temp = tempfile::TempDir::new().unwrap();
        let work = temp.path();
        let mut stage = Stage::new("s1".into(), None);
        stage.id = "s1".into();
        stage.status = StageStatus::Executing;
        create_stage(&stage, work).unwrap();
        crate::native_worker::gate::tests::seed_active_worker(work, "s1", "unit");
        for kill in [true, false] {
            let error = reset_with(work, "s1", false, kill, &Runtime).unwrap_err();
            assert!(format!("{error:#}").contains("running native workers"));
            assert_eq!(
                load_stage("s1", work).unwrap().status,
                StageStatus::Executing
            );
        }
    }
}
