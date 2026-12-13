//! Unit tests for [`super::live_agents_for`]: a stage's live agents must
//! exclude an adjudication session, since the judge is not an agent working
//! the stage.

use super::*;
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::{load_stage, save_stage, update_stage};
use crate::models::session::{Session, SessionExitReason, SessionStatus};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use anyhow::{bail, Result};
use std::path::Path;
use tempfile::TempDir;

/// A scratch work directory.
fn work_dir() -> TempDir {
    TempDir::new().unwrap()
}

fn session_for(stage_id: &str, status: SessionStatus) -> Session {
    let mut session = Session::new();
    session.assign_to_stage(stage_id.to_string());
    session.status = status;
    session
}

/// The PID file the wrapper script writes at spawn, naming this test process
/// so the identity probe answers `VerifiedAlive`.
fn spawn_a_live_agent(work: &std::path::Path, session: &Session) {
    write_test_pid_identity(work, session, std::process::id()).unwrap();
}

fn executing_stage(work: &Path, session: Option<&Session>) {
    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    stage.status = StageStatus::Executing;
    stage.session = session.map(|item| item.id.clone());
    save_stage(&stage, work).unwrap();
}

#[derive(Clone, Copy)]
enum FakeProbe {
    Gone,
    Alive,
    Error,
}

struct FakeRuntime {
    probe: FakeProbe,
    missing_identity: bool,
}

impl loop_recovery::ResetRuntime for FakeRuntime {
    fn kill(&self, _work_dir: &Path, _agents: &[LiveAgent]) {}

    fn identity_missing(&self, _work_dir: &Path, _agent: &LiveAgent) -> bool {
        self.missing_identity
    }

    fn is_alive(&self, _work_dir: &Path, _agent: &LiveAgent) -> Result<bool> {
        match self.probe {
            FakeProbe::Gone => Ok(false),
            FakeProbe::Alive => Ok(true),
            FakeProbe::Error => bail!("injected probe failure"),
        }
    }

    fn wait(&self) {}
}

/// An agent that takes `polls` liveness probes to exit, as `claude` does while
/// it runs its shutdown hooks.
struct SlowExitRuntime {
    polls_left: std::cell::Cell<usize>,
}

impl loop_recovery::ResetRuntime for SlowExitRuntime {
    fn kill(&self, _work_dir: &Path, _agents: &[LiveAgent]) {}

    fn identity_missing(&self, _work_dir: &Path, _agent: &LiveAgent) -> bool {
        false
    }

    fn is_alive(&self, _work_dir: &Path, _agent: &LiveAgent) -> Result<bool> {
        let left = self.polls_left.get();
        self.polls_left.set(left.saturating_sub(1));
        Ok(left > 0)
    }

    fn wait(&self) {}
}

fn assert_reset_refused_without_mutation(work: &Path, session: &Session, error: anyhow::Error) {
    assert!(error.to_string().contains(&session.id));
    let stage = load_stage("alpha", work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session.as_deref(), Some(session.id.as_str()));
    let persisted = load_session_exact(work, &session.id).unwrap().unwrap();
    assert_eq!(persisted.status, SessionStatus::Running);
    assert_eq!(persisted.exit_reason, None);
}

#[test]
fn live_agents_for_excludes_a_live_adjudication_session() {
    let temp = work_dir();
    let work = temp.path();

    let stage_session = session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(work, &stage_session);
    save_session(&stage_session, work).unwrap();

    let mut adjudication = Session::new_adjudication("alpha");
    adjudication.status = SessionStatus::Running;
    spawn_a_live_agent(work, &adjudication);
    save_session(&adjudication, work).unwrap();

    let agents = live_agents_for(work, "alpha").unwrap();
    assert_eq!(
        agents.len(),
        1,
        "the adjudication session must not count as a live agent"
    );
    match &agents[0] {
        LiveAgent::Known(session) => assert_eq!(session.id, stage_session.id),
        LiveAgent::Orphan(_) => panic!("expected the stage's own session, not an orphan"),
    }
}

#[test]
fn reset_refuses_a_surviving_target_without_mutating_ownership() {
    let temp = work_dir();
    let session = session_for("alpha", SessionStatus::Running);
    save_session(&session, temp.path()).unwrap();
    executing_stage(temp.path(), Some(&session));
    let runtime = FakeRuntime {
        probe: FakeProbe::Alive,
        missing_identity: false,
    };

    let error = loop_recovery::reset_with(temp.path(), "alpha", false, true, &runtime).unwrap_err();

    assert_reset_refused_without_mutation(temp.path(), &session, error);
}

#[test]
fn reset_refuses_a_probe_error_without_mutating_ownership() {
    let temp = work_dir();
    let session = session_for("alpha", SessionStatus::Running);
    save_session(&session, temp.path()).unwrap();
    executing_stage(temp.path(), Some(&session));
    let runtime = FakeRuntime {
        probe: FakeProbe::Error,
        missing_identity: false,
    };

    let error = loop_recovery::reset_with(temp.path(), "alpha", false, true, &runtime).unwrap_err();

    assert!(error.to_string().contains("probe error"));
    assert_reset_refused_without_mutation(temp.path(), &session, error);
}

#[test]
fn reset_refuses_a_tracked_session_without_pid_identity() {
    let temp = work_dir();
    let session = session_for("alpha", SessionStatus::Running);
    save_session(&session, temp.path()).unwrap();
    executing_stage(temp.path(), Some(&session));
    let runtime = FakeRuntime {
        probe: FakeProbe::Gone,
        missing_identity: true,
    };

    let error = loop_recovery::reset_with(temp.path(), "alpha", false, true, &runtime).unwrap_err();

    assert!(error.to_string().contains("PID identity unknown"));
    assert_reset_refused_without_mutation(temp.path(), &session, error);
}

#[test]
fn reset_records_operator_stop_only_after_all_targets_are_gone() {
    let temp = work_dir();
    let session = session_for("alpha", SessionStatus::Running);
    save_session(&session, temp.path()).unwrap();
    executing_stage(temp.path(), Some(&session));
    let runtime = FakeRuntime {
        probe: FakeProbe::Gone,
        missing_identity: false,
    };

    loop_recovery::reset_with(temp.path(), "alpha", false, true, &runtime).unwrap();

    let stage = load_stage("alpha", temp.path()).unwrap();
    assert_eq!(stage.status, StageStatus::WaitingForDeps);
    assert_eq!(stage.session, None);
    let persisted = load_session_exact(temp.path(), &session.id)
        .unwrap()
        .unwrap();
    assert_eq!(persisted.status, SessionStatus::ContextExhausted);
    assert_eq!(persisted.exit_reason, Some(SessionExitReason::OperatorStop));
}

#[test]
fn reset_without_live_agents_still_resets_the_stage() {
    let temp = work_dir();
    executing_stage(temp.path(), None);
    let runtime = FakeRuntime {
        probe: FakeProbe::Error,
        missing_identity: true,
    };

    loop_recovery::reset_with(temp.path(), "alpha", true, true, &runtime).unwrap();

    let stage = load_stage("alpha", temp.path()).unwrap();
    assert_eq!(stage.status, StageStatus::WaitingForDeps);
    assert_eq!(stage.session, None);
}

#[test]
fn reset_closes_open_disputes() {
    let temp = work_dir();
    executing_stage(temp.path(), None);
    let open = temp.path().join("disputes/alpha/1");
    let applied = temp.path().join("disputes/alpha/2");
    std::fs::create_dir_all(&open).unwrap();
    std::fs::create_dir_all(&applied).unwrap();
    std::fs::write(applied.join("applied.marker"), "").unwrap();
    let runtime = FakeRuntime {
        probe: FakeProbe::Error,
        missing_identity: true,
    };

    loop_recovery::reset_with(temp.path(), "alpha", true, true, &runtime).unwrap();

    assert!(temp.path().join("disputes/alpha/1/closed.marker").exists());
    assert!(!temp.path().join("disputes/alpha/2/closed.marker").exists());
}

#[test]
fn reset_clears_the_stall_recovery_counter() {
    let temp = work_dir();
    executing_stage(temp.path(), None);
    update_stage("alpha", temp.path(), |stage| {
        stage.stall_recoveries = 2;
        Ok(())
    })
    .unwrap();
    let runtime = FakeRuntime {
        probe: FakeProbe::Error,
        missing_identity: true,
    };

    loop_recovery::reset_with(temp.path(), "alpha", true, true, &runtime).unwrap();

    assert_eq!(
        load_stage("alpha", temp.path()).unwrap().stall_recoveries,
        0
    );
}

#[test]
fn reset_archives_the_review_reason_and_merge_conflict_and_clears_the_flag() {
    use crate::models::stage::IssueKind;

    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    stage.status = StageStatus::Completed;
    stage.merged = true;
    stage.enter_merge_conflict();
    stage.review_reason = Some("resolver gave up".to_string());

    apply_reset(&mut stage, 0);

    assert_eq!(stage.status, StageStatus::WaitingForDeps);
    assert!(!stage.merge_conflict);
    assert_eq!(stage.review_reason, None);
    let archived: Vec<_> = stage
        .issue_history
        .iter()
        .map(|issue| {
            (
                issue.kind,
                issue.ended_by.as_str(),
                issue.detected_at.is_some(),
            )
        })
        .collect();
    assert_eq!(
        archived,
        [
            (
                IssueKind::MergeConflict,
                "MergeConflict -> WaitingForDeps",
                true
            ),
            (IssueKind::Review, "MergeConflict -> WaitingForDeps", false),
        ]
    );

    apply_reset(&mut stage, 0);
    assert_eq!(
        stage.issue_history.len(),
        2,
        "a repeated reset archives nothing"
    );
}

#[test]
fn retry_delta_clears_the_stall_recovery_counter() {
    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    stage.status = StageStatus::Blocked;
    stage.stall_recoveries = 2;
    let planned = stage.clone();

    crate::commands::stage::skip_retry::apply_retry_delta(&mut stage, &planned, false).unwrap();

    assert_eq!(stage.stall_recoveries, 0);
    assert_eq!(stage.status, StageStatus::Queued);
}

#[test]
fn reset_waits_out_an_agent_that_is_slow_to_exit() {
    let temp = work_dir();
    let session = session_for("alpha", SessionStatus::Running);
    save_session(&session, temp.path()).unwrap();
    executing_stage(temp.path(), Some(&session));
    // 80 probes at the 50ms interval is 4s: past the old 2s window, inside the
    // current 6s one.
    let runtime = SlowExitRuntime {
        polls_left: std::cell::Cell::new(80),
    };

    loop_recovery::reset_with(temp.path(), "alpha", false, true, &runtime).unwrap();

    let stage = load_stage("alpha", temp.path()).unwrap();
    assert_eq!(stage.session, None);
}

/// A blocked stage with two contract disputes filed and every run limit used.
fn stage_with_spent_limits() -> Stage {
    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    stage.status = StageStatus::Blocked;
    stage.tally.contract_disputes = 2;
    stage.retry.failed_runs = 8;
    stage.retry.failed_runs_fingerprint = Some("abc".to_string());
    stage.retry.failed_runs_job = Some("job-8".to_string());
    stage
}

fn contract_spent(stage: &Stage) -> u32 {
    let kind = crate::models::dispute::DisputeKind::Contract {
        contract_ids: Vec::new(),
        replacements: Vec::new(),
    };
    crate::models::stage::dispute_budgets::spent(stage, &kind)
}

fn assert_run_limits_released(stage: &Stage, since: chrono::DateTime<chrono::Utc>) {
    assert_eq!(stage.retry.failed_runs, 0);
    assert_eq!(stage.retry.failed_runs_fingerprint, None);
    assert_eq!(stage.retry.failed_runs_job, None);
    assert!(stage.retry.review_release_at.is_some_and(|at| at >= since));
}

#[test]
fn reset_releases_the_dispute_budgets_and_run_limits() {
    let mut stage = stage_with_spent_limits();
    let before = chrono::Utc::now();

    apply_reset(&mut stage, 0);

    assert_eq!(contract_spent(&stage), 0);
    assert_eq!(stage.tally.contract_disputes, 2);
    assert_run_limits_released(&stage, before);
}

#[test]
fn retry_delta_releases_run_limits_and_leaves_dispute_budgets_spent() {
    let mut stage = stage_with_spent_limits();
    let planned = stage.clone();
    let before = chrono::Utc::now();

    crate::commands::stage::skip_retry::apply_retry_delta(&mut stage, &planned, false).unwrap();

    assert_eq!(contract_spent(&stage), 2);
    assert_run_limits_released(&stage, before);
}

#[test]
fn reset_rebases_the_amendment_baseline_on_the_charged_amendments() {
    let temp = work_dir();
    let plan_versions = temp.path().join("plan_versions");
    std::fs::create_dir_all(&plan_versions).unwrap();
    std::fs::write(
        plan_versions.join("audit.md"),
        "# Plan Amendment Audit\n\n\
         | version | stage_id | field | op | index | applied_at | dispute_id | reason |\n\
         |---------|----------|-------|----|-------|------------|------------|--------|\n\
         | 1 | alpha | acceptance | replace | 0 | 2026-09-14T10:00:00Z | 1.0 |  |\n\
         | 2 | alpha | acceptance | replace | 0 | 2026-09-14T10:00:00Z | 2.0 |  |\n",
    )
    .unwrap();
    executing_stage(temp.path(), None);
    update_stage("alpha", temp.path(), |stage| {
        stage.tally.approved.amendments = 2;
        Ok(())
    })
    .unwrap();
    let runtime = FakeRuntime {
        probe: FakeProbe::Gone,
        missing_identity: false,
    };

    loop_recovery::reset_with(temp.path(), "alpha", false, false, &runtime).unwrap();

    let stage = load_stage("alpha", temp.path()).unwrap();
    assert_eq!(stage.tally.approved.amendments, 2);
}
