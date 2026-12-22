//! Unit tests for the session write-ahead invariant in [`super`]: a stage is
//! `Executing` only if `stage.session` names a session record that exists on
//! disk, and the executor never spawns a second agent over one that is still
//! alive.

use super::*;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{load_stage, save_stage, update_stage};
use crate::models::failure::FailureType;
use crate::models::session::{Session, SessionStatus};
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::plan::ExecutionGraph;
use std::path::Path;
use tempfile::TempDir;

/// A scratch `.loom/work` directory.
fn work_dir() -> TempDir {
    let temp = TempDir::new().unwrap();
    let work = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(&work).unwrap();
    temp
}

fn orchestrator_for(work_dir: &Path, repo_root: &Path) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: work_dir.to_path_buf(),
        repo_root: repo_root.to_path_buf(),
        enable_skill_routing: false,
        ..Default::default()
    };
    Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap()
}

fn stage_at(work_dir: &Path, stage_id: &str, status: StageStatus) {
    let mut stage = Stage::new(stage_id.to_string(), None);
    stage.id = stage_id.to_string();
    stage.status = status;
    save_stage(&stage, work_dir).unwrap();
}

fn session_for(stage_id: &str, status: SessionStatus) -> Session {
    let mut session = Session::new();
    session.assign_to_stage(stage_id.to_string());
    session.status = status;
    session
}

/// The PID file the wrapper script writes at spawn, naming this test process
/// so the identity probe answers `VerifiedAlive`.
fn spawn_a_live_agent(work_dir: &Path, session: &Session) {
    write_test_pid_identity(work_dir, session, std::process::id()).unwrap();
}

/// The bug this pins (see stage_executor.rs): a daemon crash leaves a stage
/// `Executing` with a live-but-unreachable session, and `loom stage reset` (or
/// any path that walks the stage back to `Queued`) must not cause
/// `start_stage` to spawn a second agent into the same worktree. It must
/// adopt the still-live session instead.
#[test]
fn start_stage_adopts_a_live_session_instead_of_spawning_a_duplicate() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");

    // Simulates the post-`loom stage reset` state: back to Queued, but the
    // first agent never actually stopped.
    stage_at(&work, "alpha", StageStatus::Queued);
    let live = session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &live);
    save_session(&live, &work).unwrap();

    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.start_stage("alpha").unwrap();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(
        after.status,
        StageStatus::Executing,
        "adopting a live session must still move the stage into Executing"
    );
    assert_eq!(
        after.session.as_deref(),
        Some(live.id.as_str()),
        "the stage must link to the live session, not spawn a new one"
    );

    let tracked = orchestrator
        .active_sessions
        .get("alpha")
        .expect("the adopted session must be tracked so the monitor watches it");
    assert_eq!(tracked.id, live.id);

    let session_files: Vec<_> = std::fs::read_dir(work.join("sessions"))
        .unwrap()
        .filter_map(|e| e.ok())
        .collect();
    assert_eq!(
        session_files.len(),
        1,
        "adopting must not write a second session record"
    );
}

/// Adoption must use the stage's OWN worker kind, not "newest live session
/// found": an adjudication session carries the stage's own `stage_id` and
/// would otherwise win by being spawned later.
#[test]
fn adoption_prefers_the_stage_worker_over_a_newer_adjudication_session() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");

    stage_at(&work, "alpha", StageStatus::Queued);

    let stage_session = session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &stage_session);
    save_session(&stage_session, &work).unwrap();

    let mut adjudication = Session::new_adjudication("alpha");
    adjudication.status = SessionStatus::Running;
    adjudication.created_at = stage_session.created_at + chrono::Duration::seconds(60);
    spawn_a_live_agent(&work, &adjudication);
    save_session(&adjudication, &work).unwrap();

    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.start_stage("alpha").unwrap();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(
        after.session.as_deref(),
        Some(stage_session.id.as_str()),
        "the stage's own worker must be adopted, not the newer adjudication session"
    );
    assert_eq!(
        orchestrator
            .active_sessions
            .get("alpha")
            .map(|s| s.id.as_str()),
        Some(stage_session.id.as_str())
    );
}

/// A different session already tracked in memory than the newest live
/// session found on disk must escalate, not silently pick a side — two
/// agents may be working the same worktree.
#[test]
fn adoption_refuses_when_a_different_session_is_already_tracked() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");

    stage_at(&work, "alpha", StageStatus::Queued);

    let stage_session = session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &stage_session);
    save_session(&stage_session, &work).unwrap();

    let mut orchestrator = orchestrator_for(&work, temp.path());
    let other = session_for("alpha", SessionStatus::Running);
    orchestrator
        .active_sessions
        .insert("alpha".to_string(), other.clone());

    orchestrator.start_stage("alpha").unwrap();

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Blocked);
    assert_eq!(
        after.failure_info.map(|f| f.failure_type),
        Some(FailureType::InfrastructureError)
    );
    assert!(after.session.is_none());
    assert_eq!(
        orchestrator
            .active_sessions
            .get("alpha")
            .map(|s| s.id.as_str()),
        Some(other.id.as_str()),
        "the already-tracked session must survive the refused adoption"
    );
}

/// The write-ahead invariant's failure side: every failure between the
/// write-ahead `save_session` and a successful spawn must undo it, leaving no
/// session record and no `stage.session` link — never a stage pointing at a
/// session for an agent that never started. `block_and_undo_session` is the
/// single helper every such failure path calls, so exercising it directly
/// proves the contract every one of those call sites relies on.
#[test]
fn block_and_undo_session_leaves_no_session_record_and_no_stage_link() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");

    stage_at(&work, "alpha", StageStatus::Executing);
    let mut session = Session::new();
    session.assign_to_stage("alpha".to_string());
    save_session(&session, &work).unwrap();
    update_stage("alpha", &work, |current| {
        current.assign_session(session.id.clone());
        Ok(())
    })
    .unwrap();
    // Sanity: the write-ahead is really there before we undo it.
    assert!(work
        .join("sessions")
        .join(format!("{}.md", session.id))
        .exists());

    let mut orchestrator = orchestrator_for(&work, temp.path());
    orchestrator.block_and_undo_session(
        "alpha",
        &session.id,
        FailureType::InfrastructureError,
        "simulated pre-spawn failure".to_string(),
    );

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Blocked);
    assert!(
        after.session.is_none(),
        "the stage must not still name a session that no longer exists on disk"
    );
    assert!(
        !work
            .join("sessions")
            .join(format!("{}.md", session.id))
            .exists(),
        "the write-ahead session record must be removed"
    );
}

/// Acceptance: a stage's sandbox validation at spawn writes nothing to
/// either the main repo's or its worktree's `.claude/settings.local.json` —
/// the capsule built at spawn (`launch/session_settings.rs`) carries the
/// resolved settings into the session directly. Both files are made
/// read-only before validation runs; a write attempt would fail loudly
/// (`std::fs::write` on a 0444 file returns `EACCES`), so a `true` result and
/// untouched bytes together prove no write was attempted.
#[test]
fn validate_stage_sandbox_writes_nothing_to_local_settings() {
    use std::os::unix::fs::PermissionsExt;

    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");
    let repo_root = temp.path();

    let repo_settings = repo_root.join(".claude").join("settings.local.json");
    std::fs::create_dir_all(repo_settings.parent().unwrap()).unwrap();
    std::fs::write(&repo_settings, r#"{"repo":true}"#).unwrap();
    std::fs::set_permissions(&repo_settings, std::fs::Permissions::from_mode(0o444)).unwrap();

    let worktree_settings = repo_root
        .join(".worktrees")
        .join("stage-1")
        .join(".claude")
        .join("settings.local.json");
    std::fs::create_dir_all(worktree_settings.parent().unwrap()).unwrap();
    std::fs::write(&worktree_settings, r#"{"worktree":true}"#).unwrap();
    std::fs::set_permissions(&worktree_settings, std::fs::Permissions::from_mode(0o444)).unwrap();

    let mut orchestrator = orchestrator_for(&work, repo_root);
    let stage = Stage::new("stage under test".to_string(), None);

    let ok = orchestrator.validate_stage_sandbox(&stage, "stage-1", "session-1");

    // Restore write permission before asserting, so a failing assertion does
    // not leave a read-only fixture behind for TempDir's cleanup.
    std::fs::set_permissions(&repo_settings, std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::set_permissions(&worktree_settings, std::fs::Permissions::from_mode(0o644)).unwrap();

    assert!(ok, "a default sandbox config must validate");
    assert_eq!(
        std::fs::read_to_string(&repo_settings).unwrap(),
        r#"{"repo":true}"#,
        "the main repo's local settings must be untouched"
    );
    assert_eq!(
        std::fs::read_to_string(&worktree_settings).unwrap(),
        r#"{"worktree":true}"#,
        "the worktree's local settings must be untouched"
    );
}

/// Acceptance: a stage spawn with an invalid sandbox config still blocks
/// with `SandboxSetupFailure`, not a propagated error that would kill the
/// daemon while the stage sits Executing with no session.
#[test]
fn validate_stage_sandbox_blocks_an_invalid_config() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");

    stage_at(&work, "alpha", StageStatus::Executing);

    let mut orchestrator = orchestrator_for(&work, temp.path());
    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    stage.sandbox.enabled = Some(false);

    let ok = orchestrator.validate_stage_sandbox(&stage, "alpha", "session-does-not-exist");
    assert!(!ok, "an invalid sandbox config must refuse to spawn");

    let after = load_stage("alpha", &work).unwrap();
    assert_eq!(after.status, StageStatus::Blocked);
    assert_eq!(
        after.failure_info.map(|f| f.failure_type),
        Some(FailureType::SandboxSetupFailure)
    );
}

#[test]
fn knowledge_and_worktree_preflights_agree_on_policy() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");
    stage_at(&work, "alpha", StageStatus::Executing);
    let mut orchestrator = orchestrator_for(&work, temp.path());
    let mut stage = Stage::new("alpha".to_string(), None);
    stage.id = "alpha".to_string();
    assert_eq!(
        orchestrator
            .validate_knowledge_sandbox(&stage, "alpha")
            .unwrap(),
        orchestrator.validate_stage_sandbox(&stage, "alpha", "session-does-not-exist")
    );
    stage.sandbox.enabled = Some(false);
    assert_eq!(
        orchestrator
            .validate_knowledge_sandbox(&stage, "alpha")
            .unwrap(),
        orchestrator.validate_stage_sandbox(&stage, "alpha", "session-does-not-exist")
    );
}

fn contract_session_for(stage_id: &str, status: SessionStatus) -> Session {
    let mut session = Session::new_contract(stage_id);
    session.status = status;
    session
}

fn save_stage_with_contract_session(work_dir: &Path, stage_id: &str, contract_session: &str) {
    let mut stage = Stage::new(stage_id.to_string(), None);
    stage.id = stage_id.to_string();
    stage.status = StageStatus::Executing;
    stage.unit_record.contract_session = Some(contract_session.to_string());
    save_stage(&stage, work_dir).unwrap();
}

/// The eviction guard: a second insert for a stage whose tracked session is
/// still alive must not replace it. Silent replacement is how the daemon
/// stopped monitoring an original session the moment a duplicate spawned
/// into the same worktree.
#[test]
fn insert_active_session_refuses_to_evict_a_live_entry() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");
    let mut orchestrator = orchestrator_for(&work, temp.path());

    let incumbent = session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &incumbent);
    let incumbent_id = incumbent.id.clone();
    assert!(orchestrator.insert_active_session("alpha", incumbent));

    let challenger = session_for("alpha", SessionStatus::Running);
    assert!(!orchestrator.insert_active_session("alpha", challenger));

    let kept = orchestrator
        .active_sessions
        .get("alpha")
        .expect("the incumbent must still be tracked");
    assert_eq!(
        kept.id, incumbent_id,
        "a live tracked session must survive a second insert for the same stage"
    );
}

#[test]
fn a_contract_session_is_tracked_beside_a_live_stage_session() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");
    let mut orchestrator = orchestrator_for(&work, temp.path());

    let stage_session = session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &stage_session);
    let stage_session_id = stage_session.id.clone();
    assert!(orchestrator.insert_active_session("alpha", stage_session));

    let writer = contract_session_for("alpha", SessionStatus::Running);
    let writer_id = writer.id.clone();
    save_stage_with_contract_session(&work, "alpha", &writer_id);
    assert!(orchestrator.insert_active_session("alpha", writer));

    let kept_stage = orchestrator
        .active_sessions
        .get("alpha")
        .expect("the live stage session must stay in active_sessions");
    assert_eq!(kept_stage.id, stage_session_id);
    let tracked_writer = super::super::companion::live_contract_session(&orchestrator, "alpha")
        .expect("the contract writer must be tracked in the companion slot");
    assert_eq!(tracked_writer.id, writer_id);
}

#[test]
fn a_second_live_contract_session_is_refused() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");
    let mut orchestrator = orchestrator_for(&work, temp.path());

    let incumbent = contract_session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &incumbent);
    let incumbent_id = incumbent.id.clone();
    save_stage_with_contract_session(&work, "alpha", &incumbent_id);
    assert!(orchestrator.insert_active_session("alpha", incumbent));

    let challenger = contract_session_for("alpha", SessionStatus::Running);
    assert!(!orchestrator.insert_active_session("alpha", challenger));

    let kept = super::super::companion::live_contract_session(&orchestrator, "alpha")
        .expect("the live contract writer must stay tracked");
    assert_eq!(
        kept.id, incumbent_id,
        "a live contract writer must survive a second contract insert for the same stage"
    );
}

/// The launch path names the new writer in the stage before tracking it, so the
/// guard cannot go by the stage record.
#[test]
fn a_live_writer_is_kept_when_the_stage_already_names_its_successor() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");
    let mut orchestrator = orchestrator_for(&work, temp.path());

    let incumbent = contract_session_for("alpha", SessionStatus::Running);
    spawn_a_live_agent(&work, &incumbent);
    let incumbent_id = incumbent.id.clone();
    save_stage_with_contract_session(&work, "alpha", &incumbent_id);
    assert!(orchestrator.insert_active_session("alpha", incumbent));

    let successor = contract_session_for("alpha", SessionStatus::Running);
    crate::fs::stage_store::update_stage("alpha", &work, |stage| {
        stage.unit_record.contract_session = Some(successor.id.clone());
        Ok(())
    })
    .unwrap();
    assert!(!orchestrator.insert_active_session("alpha", successor));

    assert_eq!(orchestrator.contract_sessions["alpha"].id, incumbent_id);
}

/// An incumbent killed out from under the daemon (`loom stage reset
/// --kill-session`) leaves a dead in-memory entry; the replacement session
/// must take its place or it is never monitored.
#[test]
fn insert_active_session_replaces_a_dead_entry() {
    let temp = work_dir();
    let work = temp.path().join(".loom").join("work");
    let mut orchestrator = orchestrator_for(&work, temp.path());

    // No PID file is written for the incumbent, so the probe reads it as dead.
    let incumbent = session_for("alpha", SessionStatus::Running);
    assert!(orchestrator.insert_active_session("alpha", incumbent));

    let replacement = session_for("alpha", SessionStatus::Running);
    let replacement_id = replacement.id.clone();
    assert!(orchestrator.insert_active_session("alpha", replacement));

    let tracked = orchestrator
        .active_sessions
        .get("alpha")
        .expect("the replacement must be tracked");
    assert_eq!(
        tracked.id, replacement_id,
        "a dead incumbent must be replaced by the new session"
    );
}

#[path = "stage_executor_pass_tests.rs"]
mod pass_tests;
