//! A stage session and the contract writer beside it, across a daemon restart
//! and a new start of the stage: each is adopted, recovered and repaired in its
//! own slot, and the end of one leaves the other alone.
//!
//! A live agent has a PID identity naming this test process. A dead one has a
//! record five minutes old and no identity.

use std::path::{Path, PathBuf};

use chrono::{Duration, Utc};
use serial_test::serial;
use tempfile::TempDir;

use super::*;
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::{create_stage, load_stage};
use crate::models::session::{SessionStatus, SessionType};
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::plan::schema::StageDefinition;
use crate::plan::ExecutionGraph;
use crate::process::is_process_alive;
use crate::verify::contracts::store::{attempts_spent, spend_attempt};
use crate::verify::contracts::test_support::{contract_stage, contract_worktree};

use super::super::contract_budget::MAX_CONTRACT_RESPAWNS;

const STAGE: &str = "alpha";

/// Points `LOOM_HOOKS_DIR` at an existing directory and restores the previous
/// value on drop: a spawn refuses a host with no hooks directory.
struct HooksDirGuard {
    _dir: TempDir,
    original: Option<std::ffi::OsString>,
}

impl HooksDirGuard {
    fn install() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let original = std::env::var_os("LOOM_HOOKS_DIR");
        std::env::set_var("LOOM_HOOKS_DIR", dir.path());
        Self {
            _dir: dir,
            original,
        }
    }
}

impl Drop for HooksDirGuard {
    fn drop(&mut self) {
        match &self.original {
            Some(value) => std::env::set_var("LOOM_HOOKS_DIR", value),
            None => std::env::remove_var("LOOM_HOOKS_DIR"),
        }
    }
}

struct Scene {
    temp: TempDir,
    work: PathBuf,
}

impl Scene {
    fn new() -> Self {
        let temp = TempDir::new().unwrap();
        let work = temp.path().join(".loom").join("work");
        std::fs::create_dir_all(&work).unwrap();
        Self { temp, work }
    }

    /// The record of a `Running` session of `kind`, five minutes old.
    fn dead(&self, kind: SessionType) -> Session {
        let mut session = session_of(kind);
        session.status = SessionStatus::Running;
        session.created_at = Utc::now() - Duration::minutes(5);
        save_session(&session, &self.work).unwrap();
        session
    }

    fn live(&self, kind: SessionType) -> Session {
        let session = self.dead(kind);
        write_test_pid_identity(&self.work, &session, std::process::id()).unwrap();
        session
    }

    /// The executing v2 stage with one unfrozen contract, naming both agents.
    fn write_stage(&self, session: Option<&str>, writer: Option<&str>) {
        self.write_stage_in(StageStatus::Executing, session, writer);
    }

    fn write_stage_in(&self, status: StageStatus, session: Option<&str>, writer: Option<&str>) {
        let mut stage = contract_stage(STAGE, "");
        stage.status = status;
        stage.session = session.map(str::to_string);
        stage.unit_record.contract_session = writer.map(str::to_string);
        create_stage(&stage, &self.work).unwrap();
    }

    /// A daemon that has just started: it tracks no session.
    fn restarted(&self, manual_mode: bool) -> Orchestrator {
        let config = OrchestratorConfig {
            work_dir: self.work.clone(),
            repo_root: self.temp.path().to_path_buf(),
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
        orchestrator.graph.mark_executing(STAGE).unwrap();
        orchestrator
    }

    fn stage(&self) -> Stage {
        load_stage(STAGE, &self.work).unwrap()
    }

    fn named_writer(&self) -> Option<String> {
        self.stage().unit_record.contract_session
    }

    /// The ids of the session records of `kind` on disk.
    fn records(&self, kind: SessionType) -> Vec<String> {
        std::fs::read_dir(self.work.join("sessions"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
            .map(|path| path.file_stem().unwrap().to_str().unwrap().to_string())
            .filter(|id| {
                let record = load_session_exact(&self.work, id).unwrap().unwrap();
                record.session_type == kind
            })
            .collect()
    }

    fn attempts(&self) -> u32 {
        attempts_spent(&self.work, STAGE).unwrap()
    }
}

fn session_of(kind: SessionType) -> Session {
    if kind == SessionType::Contract {
        return Session::new_contract(STAGE);
    }
    let mut session = Session::new();
    session.assign_to_stage(STAGE.to_string());
    session
}

fn assert_slots(orchestrator: &Orchestrator, session: Option<&Session>, writer: Option<&Session>) {
    let id = |session: &Session| session.id.clone();
    let tracked = orchestrator.active_sessions.get(STAGE).map(id);
    assert_eq!(tracked, session.map(id), "the stage slot");
    let tracked = orchestrator.contract_sessions.get(STAGE).map(id);
    assert_eq!(tracked, writer.map(id), "the writer slot");
}

#[test]
fn restart_adopts_both_sessions_each_into_its_slot() {
    let scene = Scene::new();
    let worker = scene.live(SessionType::Stage);
    let writer = scene.live(SessionType::Contract);
    scene.write_stage(Some(&worker.id), Some(&writer.id));
    let mut orchestrator = scene.restarted(false);

    assert_eq!(orchestrator.recover_current_sessions().unwrap(), 0);

    assert_slots(&orchestrator, Some(&worker), Some(&writer));
    assert_eq!(
        scene.records(SessionType::Stage),
        std::slice::from_ref(&worker.id)
    );
    assert_eq!(
        scene.records(SessionType::Contract),
        std::slice::from_ref(&writer.id)
    );
    assert_eq!(scene.stage().session, Some(worker.id));
    assert_eq!(scene.named_writer(), Some(writer.id));
}

#[test]
fn a_dead_writer_after_restart_leaves_the_live_stage_session_untouched() {
    // A stage waiting for the operator waits for its stage session.
    for status in [StageStatus::Executing, StageStatus::WaitingForInput] {
        let scene = Scene::new();
        let worker = scene.live(SessionType::Stage);
        let writer = scene.dead(SessionType::Contract);
        scene.write_stage_in(status.clone(), Some(&worker.id), Some(&writer.id));
        let mut orchestrator = scene.restarted(false);

        assert_eq!(orchestrator.recover_current_sessions().unwrap(), 1);

        let stage = scene.stage();
        assert_eq!(stage.status, status);
        assert_eq!(stage.session.as_ref(), Some(&worker.id));
        assert_eq!(stage.unit_record.contract_session, None);
        assert_eq!(scene.attempts(), 1, "{status:?}");
        assert_slots(&orchestrator, Some(&worker), None);
    }
}

/// A writer that cannot be judged yet stays named, untracked and uncharged,
/// and does not take the stage session's place among the deferred records.
#[test]
fn a_young_writer_after_restart_stays_named() {
    let scene = Scene::new();
    let worker = scene.live(SessionType::Stage);
    let mut writer = session_of(SessionType::Contract);
    writer.status = SessionStatus::Running;
    save_session(&writer, &scene.work).unwrap();
    scene.write_stage(Some(&worker.id), Some(&writer.id));
    let mut orchestrator = scene.restarted(false);

    assert_eq!(orchestrator.recover_current_sessions().unwrap(), 0);

    assert_eq!(scene.named_writer(), Some(writer.id));
    assert_eq!(scene.attempts(), 0);
    assert!(orchestrator.deferred_orphans.is_empty());
    assert_slots(&orchestrator, Some(&worker), None);
}

/// Restart with the stage session dead and the writer at work.
fn restart_beside_a_live_writer(scene: &Scene, manual_mode: bool) -> (Orchestrator, Session) {
    let worker = scene.dead(SessionType::Stage);
    let writer = scene.live(SessionType::Contract);
    scene.write_stage(Some(&worker.id), Some(&writer.id));
    let mut orchestrator = scene.restarted(manual_mode);

    assert_eq!(orchestrator.recover_current_sessions().unwrap(), 1);

    let stage = scene.stage();
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.session, None);
    (orchestrator, writer)
}

#[test]
fn a_dead_stage_session_after_restart_keeps_the_live_writer_tracked() {
    let scene = Scene::new();

    let (orchestrator, writer) = restart_beside_a_live_writer(&scene, false);

    assert_slots(&orchestrator, None, Some(&writer));
    assert_eq!(scene.named_writer(), Some(writer.id));
    assert_eq!(scene.attempts(), 0);
}

#[test]
#[serial]
fn a_requeued_stage_restarts_beside_its_live_writer() {
    let _hooks = HooksDirGuard::install();
    let scene = Scene::new();
    contract_worktree(scene.temp.path(), STAGE);
    let (mut orchestrator, writer) = restart_beside_a_live_writer(&scene, true);

    orchestrator.start_stage(STAGE).unwrap();

    let stage = scene.stage();
    assert_eq!(stage.status, StageStatus::Executing);
    let session = stage.session.expect("the stage names a new session");
    assert_eq!(scene.records(SessionType::Stage), [session]);
    assert_eq!(
        scene.records(SessionType::Contract),
        std::slice::from_ref(&writer.id)
    );
    assert_eq!(
        stage.unit_record.contract_session.as_ref(),
        Some(&writer.id)
    );
    assert_eq!(orchestrator.contract_sessions[STAGE].id, writer.id);
}

/// The directory scan reads the two records in an order that depends on their
/// random ids: several fresh scenes cover both.
#[test]
fn both_dead_after_a_restart_are_charged_once_in_any_order() {
    for _ in 0..12 {
        let scene = Scene::new();
        let worker = scene.dead(SessionType::Stage);
        let writer = scene.dead(SessionType::Contract);
        scene.write_stage(Some(&worker.id), Some(&writer.id));
        let mut orchestrator = scene.restarted(false);

        orchestrator.recover_current_sessions().unwrap();

        let stage = scene.stage();
        assert_eq!(stage.status, StageStatus::Queued);
        assert_eq!(stage.session, None);
        assert_eq!(stage.unit_record.contract_session, None);
        assert_eq!(scene.attempts(), 1);
        assert_slots(&orchestrator, None, None);
    }
}

#[test]
#[serial]
fn a_spent_budget_after_restart_ends_the_live_stage_session() {
    crate::test_stand_in::require_orphan_signals!();
    let scene = Scene::new();
    let process = crate::test_stand_in::orphan();
    let worker = scene.dead(SessionType::Stage);
    write_test_pid_identity(&scene.work, &worker, process.pid()).unwrap();
    let writer = scene.dead(SessionType::Contract);
    scene.write_stage(Some(&worker.id), Some(&writer.id));
    for _ in 0..MAX_CONTRACT_RESPAWNS {
        spend_attempt(&scene.work, STAGE).unwrap();
    }
    let mut orchestrator = scene.restarted(false);

    orchestrator.recover_current_sessions().unwrap();

    let stage = scene.stage();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.session, None);
    assert_eq!(stage.unit_record.contract_session, None);
    assert_eq!(scene.attempts(), MAX_CONTRACT_RESPAWNS);
    assert!(
        !is_process_alive(process.pid()),
        "the stage session must end"
    );
    assert_slots(&orchestrator, None, None);
}

#[test]
fn repair_never_links_stage_session_to_the_writer() {
    let scene = Scene::new();
    let writer = scene.live(SessionType::Contract);
    scene.write_stage(Some("session-without-record"), Some(&writer.id));
    let mut orchestrator = scene.restarted(false);
    track_contract_session(&mut orchestrator, STAGE, writer.clone());

    orchestrator.reconcile_executing_stages();

    let stage = scene.stage();
    assert_eq!(stage.status, StageStatus::Blocked);
    assert_eq!(stage.session, None);
    let record = load_session_exact(&scene.work, &writer.id)
        .unwrap()
        .unwrap();
    assert_eq!(record.status, SessionStatus::Running);
    assert_eq!(live_contract_writers(&scene.work, &stage).unwrap().len(), 1);
    assert_slots(&orchestrator, None, Some(&writer));
}

/// A PID identity and no record: what a daemon that died before it wrote the
/// record leaves.
fn recordless_writer(work: &Path) -> Session {
    let writer = session_of(SessionType::Contract);
    write_test_pid_identity(work, &writer, std::process::id()).unwrap();
    writer
}

#[test]
fn a_recordless_contract_agent_is_registered_in_the_writer_slot() {
    let scene = Scene::new();
    let writer = recordless_writer(&scene.work);
    scene.write_stage(None, None);
    let mut orchestrator = scene.restarted(false);

    assert_eq!(orchestrator.adopt_orphaned_agents(), 1);

    assert_eq!(scene.stage().session, None);
    assert_eq!(scene.named_writer().as_ref(), Some(&writer.id));
    assert_slots(&orchestrator, None, Some(&writer));
}

#[test]
fn second_live_writer_escalates_adoption() {
    let scene = Scene::new();
    let tracked = scene.live(SessionType::Contract);
    let mut second = session_of(SessionType::Contract);
    second.status = SessionStatus::Running;
    write_test_pid_identity(&scene.work, &second, std::process::id()).unwrap();
    save_session(&second, &scene.work).unwrap();
    scene.write_stage_in(StageStatus::Queued, None, Some(&tracked.id));
    let mut orchestrator = scene.restarted(false);
    track_contract_session(&mut orchestrator, STAGE, tracked.clone());

    orchestrator.adopt_live_session_if_present(STAGE).unwrap();

    let stage = scene.stage();
    assert_eq!(stage.status, StageStatus::Blocked);
    let evidence = stage.failure_info.unwrap().evidence.join("\n");
    assert!(evidence.contains(&tracked.id), "{evidence}");
    assert!(evidence.contains(&second.id), "{evidence}");
    assert_slots(&orchestrator, None, Some(&tracked));
}

/// The tracked writer died and another one runs: nothing is in conflict.
#[test]
fn a_live_writer_replaces_a_dead_tracked_one() {
    let scene = Scene::new();
    let ended = scene.dead(SessionType::Contract);
    let writer = scene.live(SessionType::Contract);
    scene.write_stage_in(StageStatus::Queued, None, Some(&ended.id));
    let mut orchestrator = scene.restarted(false);
    track_contract_session(&mut orchestrator, STAGE, ended);

    assert_eq!(
        orchestrator.adopt_live_session_if_present(STAGE).unwrap(),
        AdoptionResult::Absent
    );

    assert_eq!(scene.named_writer().as_ref(), Some(&writer.id));
    assert_slots(&orchestrator, None, Some(&writer));
}

/// The spent budget sends the stage to review through the stage session's
/// record, which may not parse: recovery goes on for every other record.
#[test]
fn a_spent_budget_beside_an_unreadable_stage_session_does_not_fail_recovery() {
    let scene = Scene::new();
    for _ in 0..MAX_CONTRACT_RESPAWNS {
        spend_attempt(&scene.work, STAGE).unwrap();
    }
    let writer = scene.dead(SessionType::Contract);
    scene.write_stage(Some("session-unreadable"), Some(&writer.id));
    let record = scene.work.join("sessions/session-unreadable.md");
    std::fs::write(record, "not a session record").unwrap();
    let mut orchestrator = scene.restarted(false);

    orchestrator
        .recover_current_sessions()
        .expect("one unreadable record does not stop the start");

    let stage = scene.stage();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session.as_deref(), Some("session-unreadable"));
}

/// The stage session's record is judged alone, as the scan does when it reads
/// that record first.
#[test]
fn a_stage_record_read_first_leaves_nothing_of_the_dead_writer() {
    let scene = Scene::new();
    let session = scene.dead(SessionType::Stage);
    let writer = scene.dead(SessionType::Contract);
    scene.write_stage(Some(&session.id), Some(&writer.id));
    let signals = scene.work.join("signals");
    std::fs::create_dir_all(&signals).unwrap();
    let signal = signals.join(format!("{}.md", writer.id));
    std::fs::write(&signal, "signal").unwrap();
    let mut orchestrator = scene.restarted(false);
    orchestrator
        .deferred_orphans
        .insert(STAGE.to_string(), session.id.clone());

    orchestrator.recover_deferred_orphans();

    assert_eq!(scene.named_writer(), None);
    assert_eq!(attempts_spent(&scene.work, STAGE).unwrap(), 1);
    assert!(load_session_exact(&scene.work, &writer.id)
        .unwrap()
        .is_none());
    assert!(!signal.exists());
}

#[test]
fn a_recordless_agent_that_is_not_the_stages_worker_takes_no_slot() {
    for kind in [
        SessionType::Merge,
        SessionType::Adjudication,
        SessionType::Knowledge,
    ] {
        let scene = Scene::new();
        let mut agent = Session::new();
        agent.session_type = kind;
        agent.assign_to_stage(STAGE.to_string());
        write_test_pid_identity(&scene.work, &agent, std::process::id()).unwrap();
        scene.write_stage(None, None);
        let mut orchestrator = scene.restarted(false);

        orchestrator.adopt_orphaned_agents();

        assert_eq!(scene.stage().session, None, "{kind}");
        assert_slots(&orchestrator, None, None);
    }
}

#[test]
fn adoption_keeps_the_writer_the_stage_names() {
    let scene = Scene::new();
    let named = scene.live(SessionType::Contract);
    let mut newer = session_of(SessionType::Contract);
    newer.status = SessionStatus::Running;
    write_test_pid_identity(&scene.work, &newer, std::process::id()).unwrap();
    save_session(&newer, &scene.work).unwrap();
    scene.write_stage_in(StageStatus::Queued, None, Some(&named.id));
    let mut orchestrator = scene.restarted(false);

    orchestrator.adopt_live_session_if_present(STAGE).unwrap();

    assert_eq!(scene.named_writer().as_ref(), Some(&named.id));
    assert_slots(&orchestrator, None, Some(&named));
}
