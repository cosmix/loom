//! Daemon-restart recovery of a dead contract writer against the respawn
//! budget: the start after `recover_current_sessions` hands out a fresh
//! writer, so it must be charged as `ContractSessionEnded` would have charged
//! it under a watching daemon. The stage session beside it is dead too, and
//! the directory scan reads the two records in either order: the charge must
//! not depend on it.

use std::path::PathBuf;

use tempfile::TempDir;

use super::*;
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::{create_stage, load_stage};
use crate::models::session::SessionStatus;
use crate::orchestrator::core::{Orchestrator, OrchestratorConfig};
use crate::orchestrator::liveness::LivenessService;
use crate::plan::schema::StageDefinition;
use crate::plan::ExecutionGraph;
use crate::verify::contracts::store::{attempts_spent, spend_attempt};
use crate::verify::contracts::test_support::{contract_stage, write_test_freeze};

const STAGE: &str = "s1";

/// Record `session` as running for five minutes, old enough for a failed
/// liveness probe to count.
fn record_old(mut session: Session, work: &Path) -> String {
    session.status = SessionStatus::Running;
    session.created_at = chrono::Utc::now() - chrono::Duration::minutes(5);
    save_session(&session, work).unwrap();
    session.id
}

/// A `.loom/work` holding a v2 stage at `status` that names a stage session
/// and a contract writer, both dead, with `spent` replacement writers already
/// charged.
fn dead_contract_writer(status: StageStatus, spent: u32) -> (TempDir, PathBuf) {
    let temp = TempDir::new().unwrap();
    let work = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(&work).unwrap();
    let mut implementer = Session::new();
    implementer.assign_to_stage(STAGE.to_string());
    let mut stage = contract_stage(STAGE, &record_old(implementer, &work));
    stage.unit_record.contract_session = Some(record_old(Session::new_contract(STAGE), &work));
    stage.status = status;
    create_stage(&stage, &work).unwrap();
    for _ in 0..spent {
        spend_attempt(&work, STAGE).unwrap();
    }
    (temp, work)
}

/// Run the orphan pass a restarted daemon runs, every agent probed dead, and
/// return the stage it leaves.
fn recover_after_restart(temp: &TempDir, work: &Path) -> Stage {
    recover_after_restart_in_mode(temp, work, false)
}

/// [`recover_after_restart`], with the orphan pass run as `loom run --manual`
/// would run it.
fn recover_after_restart_in_mode(temp: &TempDir, work: &Path, manual_mode: bool) -> Stage {
    let config = OrchestratorConfig {
        work_dir: work.to_path_buf(),
        repo_root: temp.path().to_path_buf(),
        enable_skill_routing: false,
        manual_mode,
        ..Default::default()
    };
    let graph = ExecutionGraph::build(vec![StageDefinition {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        working_dir: ".".to_string(),
        ..Default::default()
    }])
    .unwrap();
    let mut orchestrator = Orchestrator::new(config, graph).unwrap();
    orchestrator.liveness = LivenessService::fixed_for_tests(false);

    // One or two: a stage session read first settles the writer with it.
    assert!(orchestrator.recover_current_sessions().unwrap() > 0);
    let stage = load_stage(STAGE, work).unwrap();
    assert_eq!(stage.unit_record.contract_session, None);
    stage
}

#[test]
fn a_dead_writer_below_budget_is_charged_and_requeued() {
    let (temp, work) = dead_contract_writer(StageStatus::Executing, 1);

    let stage = recover_after_restart(&temp, &work);

    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.session, None);
    assert_eq!(
        attempts_spent(&work, STAGE).unwrap(),
        2,
        "the requeue hands out a replacement writer, so it is charged"
    );
}

#[test]
fn a_dead_writer_at_budget_waits_for_a_human() {
    let (temp, work) = dead_contract_writer(StageStatus::Executing, MAX_CONTRACT_RESPAWNS);

    let stage = recover_after_restart(&temp, &work);

    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(
        stage.review_reason.as_deref(),
        Some("contract session ended 3 times without freezing contracts")
    );
    assert_eq!(stage.session, None);
    assert_eq!(stage.unit_record.contract_session, None);
    assert_eq!(attempts_spent(&work, STAGE).unwrap(), MAX_CONTRACT_RESPAWNS);
}

#[test]
fn a_dead_writer_that_froze_requeues_uncharged() {
    let (temp, work) = dead_contract_writer(StageStatus::Executing, 0);
    write_test_freeze(&work, STAGE, "writer");

    let stage = recover_after_restart(&temp, &work);

    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(
        attempts_spent(&work, STAGE).unwrap(),
        0,
        "with the contracts frozen the next spawn is the implementer"
    );
}

/// A writer at its context ceiling hands off; a watching daemon continues it
/// with a fresh writer uncharged, and so does recovery.
#[test]
fn a_writer_that_handed_off_is_continued_uncharged() {
    let (temp, work) = dead_contract_writer(StageStatus::NeedsHandoff, 0);

    let stage = recover_after_restart(&temp, &work);

    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(attempts_spent(&work, STAGE).unwrap(), 0);
}

/// A writer that filed its ceiling handoff and exited with no daemon running
/// left only the document: recovery continues it uncharged.
#[test]
fn a_writer_that_filed_a_handoff_and_exited_is_continued_uncharged() {
    let (temp, work) = dead_contract_writer(StageStatus::Executing, 1);
    let writer = load_stage(STAGE, &work)
        .unwrap()
        .unit_record
        .contract_session
        .unwrap();
    std::fs::create_dir_all(work.join("handoffs")).unwrap();
    std::fs::write(
        work.join("handoffs")
            .join(format!("{STAGE}-handoff-001.md")),
        format!("---\nsession_id: {writer}\nstage_id: {STAGE}\norigin: agent_ceiling\n---\n"),
    )
    .unwrap();

    recover_after_restart(&temp, &work);

    assert_eq!(attempts_spent(&work, STAGE).unwrap(), 1);
}

/// In manual mode loom never spawned the writer, so it has no PID-identity
/// evidence and the liveness probe reports it dead unconditionally. A
/// dead-looking-but-possibly-alive writer below budget must still requeue
/// the stage, but must not spend an attempt: charging one on every `loom run
/// --manual` restart would escalate to NeedsHumanReview within three
/// restarts regardless of whether the operator's writer is still running.
#[test]
fn a_manual_mode_dead_looking_writer_below_budget_is_requeued_uncharged() {
    let (temp, work) = dead_contract_writer(StageStatus::Executing, 1);

    let stage = recover_after_restart_in_mode(&temp, &work, true);

    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.session, None);
    assert_eq!(
        attempts_spent(&work, STAGE).unwrap(),
        1,
        "manual mode must not charge a respawn it cannot prove was needed"
    );
}

/// A dead writer cannot clear a persisted block or charge a respawn.
#[test]
fn a_dead_writer_on_a_blocked_stage_remains_blocked_uncharged() {
    let (temp, work) = dead_contract_writer(StageStatus::Blocked, 0);

    let stage = recover_after_restart(&temp, &work);

    assert_eq!(stage.status, StageStatus::Blocked);
    assert_eq!(attempts_spent(&work, STAGE).unwrap(), 0);
}

/// The restart harness runs with no git repository, so `commits_ahead` is
/// always 0 there and never exercises the handoff route; call
/// `recover_orphaned_stage` directly to pin it. A contract writer that died
/// unfrozen spends an attempt whichever route its successor takes, matching
/// the live `ContractSessionEnded` path.
#[test]
fn a_dead_unfrozen_writer_routed_to_handoff_is_charged() {
    let (_temp, work) = dead_contract_writer(StageStatus::Executing, 0);
    let mut stage = load_stage(STAGE, &work).unwrap();
    let load = |id: &Option<String>| {
        load_session_exact(&work, id.as_deref().unwrap())
            .unwrap()
            .unwrap()
    };
    let session = load(&stage.session);
    let writer = load(&stage.unit_record.contract_session);

    let recovered = super::super::orphan_adoption::recover_orphaned_stage(
        &mut stage,
        &session,
        &work,
        Ok(1),
        "main",
        false,
        Some(&writer),
    );

    assert!(recovered);
    assert_eq!(stage.status, StageStatus::NeedsHandoff);
    assert_eq!(stage.unit_record.contract_session, None);
    assert_eq!(attempts_spent(&work, STAGE).unwrap(), 1);
}

/// A writer found dead beside a requeued stage died unfrozen all the same.
#[test]
fn a_dead_writer_of_a_queued_stage_is_charged() {
    let (temp, work) = dead_contract_writer(StageStatus::Queued, 0);

    let stage = recover_after_restart(&temp, &work);

    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(attempts_spent(&work, STAGE).unwrap(), 1);
}

#[test]
fn a_dead_writer_of_a_queued_stage_with_a_spent_budget_waits_for_a_human() {
    let (temp, work) = dead_contract_writer(StageStatus::Queued, MAX_CONTRACT_RESPAWNS);

    let stage = recover_after_restart(&temp, &work);

    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.session, None);
    assert_eq!(attempts_spent(&work, STAGE).unwrap(), MAX_CONTRACT_RESPAWNS);
}
