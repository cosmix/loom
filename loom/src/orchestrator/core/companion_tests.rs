//! The contract writer's slot beside a stage session: when a writer is
//! launched, what a launch that fails costs, and what a retirement clears.
//!
//! Manual mode returns before the backend spawn, so a launch is counted by the
//! session records on disk.

use std::path::{Path, PathBuf};

use serial_test::serial;
use tempfile::TempDir;

use super::*;
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::{create_stage, load_stage};
use crate::models::session::SessionStatus;
use crate::models::stage::{Implementer, Implementers};
use crate::orchestrator::core::stage_spawn::FAILING_LAUNCH;
use crate::orchestrator::core::OrchestratorConfig;
use crate::orchestrator::signals::{generate_recovery_signal, RecoverySignalContent};
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::plan::schema::StageDefinition;
use crate::plan::ExecutionGraph;
use crate::verify::contracts::store::attempts_spent;
use crate::verify::contracts::test_support::{contract, contract_worktree, write_test_freeze};

const STAGE: &str = "test-stage";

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

/// Launches of one agent kind fail until this is dropped.
struct FailingLaunch;

impl FailingLaunch {
    fn of(kind: AgentKind) -> Self {
        FAILING_LAUNCH.set(Some(kind));
        Self
    }
}

impl Drop for FailingLaunch {
    fn drop(&mut self) {
        FAILING_LAUNCH.set(None);
    }
}

fn v2_stage(status: StageStatus, session: Option<&str>) -> Stage {
    Stage {
        id: STAGE.to_string(),
        name: "Test Stage".to_string(),
        status,
        session: session.map(str::to_string),
        working_dir: Some(".".to_string()),
        plan_version: 2,
        stage_type: StageType::Standard,
        contracts: vec![contract()],
        ..Stage::default()
    }
}

struct Fixture {
    _hooks: HooksDirGuard,
    _temp: TempDir,
    work: PathBuf,
    orchestrator: Orchestrator,
}

impl Fixture {
    /// A manual-mode orchestrator over a repository with the stage worktree.
    fn new() -> Self {
        let hooks = HooksDirGuard::install();
        let temp = tempfile::tempdir().unwrap();
        let work = temp.path().join(".loom").join("work");
        contract_worktree(temp.path(), STAGE);
        let definition = StageDefinition {
            id: STAGE.to_string(),
            name: "Test Stage".to_string(),
            working_dir: ".".to_string(),
            ..Default::default()
        };
        let config = OrchestratorConfig {
            work_dir: work.clone(),
            repo_root: temp.path().to_path_buf(),
            enable_skill_routing: false,
            manual_mode: true,
            ..Default::default()
        };
        let graph = ExecutionGraph::build(vec![definition]).unwrap();
        Self {
            _hooks: hooks,
            _temp: temp,
            work,
            orchestrator: Orchestrator::new(config, graph).unwrap(),
        }
    }

    /// The stage started from `Queued`.
    fn started() -> Self {
        let mut fx = Self::new();
        create_stage(&v2_stage(StageStatus::Queued, None), &fx.work).unwrap();
        fx.orchestrator.start_stage(STAGE).unwrap();
        fx
    }

    /// A running stage with a tracked stage session and no writer. The graph
    /// says Executing whatever `status` the file has.
    fn running(status: StageStatus) -> (Self, Session) {
        let mut fx = Self::new();
        let implementer = recorded_session(&fx.work, SessionType::Stage);
        let mut stage = v2_stage(status, Some(&implementer.id));
        stage.attempt_started_at = Some(chrono::Utc::now() - chrono::Duration::minutes(5));
        create_stage(&stage, &fx.work).unwrap();
        fx.orchestrator.graph.mark_executing(STAGE).unwrap();
        fx.orchestrator
            .active_sessions
            .insert(STAGE.to_string(), implementer.clone());
        (fx, implementer)
    }

    fn stage(&self) -> Stage {
        load_stage(STAGE, &self.work).unwrap()
    }

    /// The ids of every `Contract` session record on disk.
    fn writer_records(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(self.work.join("sessions")) else {
            return Vec::new();
        };
        entries
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
            .map(|path| path.file_stem().unwrap().to_str().unwrap().to_string())
            .filter(|id| {
                load_session_exact(&self.work, id)
                    .unwrap()
                    .is_some_and(|session| session.session_type == SessionType::Contract)
            })
            .collect()
    }
}

/// A `Running` session of `kind` for the stage, recorded on disk.
fn recorded_session(work: &Path, kind: SessionType) -> Session {
    let mut session = match kind {
        SessionType::Contract => Session::new_contract(STAGE),
        _ => {
            let mut session = Session::new();
            session.assign_to_stage(STAGE.to_string());
            session
        }
    };
    session.status = SessionStatus::Running;
    save_session(&session, work).unwrap();
    session
}

#[test]
fn needs_writer_only_while_unfrozen() {
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path();
    let stage = v2_stage(StageStatus::Queued, None);
    assert!(needs_contract_writer(&stage, work));

    let version_one = Stage {
        plan_version: 1,
        ..stage.clone()
    };
    assert!(!needs_contract_writer(&version_one, work));
    let knowledge = Stage {
        stage_type: StageType::Knowledge,
        ..stage.clone()
    };
    assert!(!needs_contract_writer(&knowledge, work));
    let without_contracts = Stage {
        contracts: Vec::new(),
        ..stage.clone()
    };
    assert!(!needs_contract_writer(&without_contracts, work));

    write_test_freeze(work, STAGE, "session-writer");
    assert!(!needs_contract_writer(&stage, work));
}

#[test]
#[serial]
fn writer_launch_failure_keeps_stage_session() {
    let _failing = FailingLaunch::of(AgentKind::Contract);
    let fx = Fixture::started();

    let stage = fx.stage();
    assert_eq!(stage.status, StageStatus::Executing);
    let implementer = stage.session.expect("the stage keeps its session");
    assert_eq!(fx.orchestrator.active_sessions[STAGE].id, implementer);
    assert_eq!(stage.unit_record.contract_session, None);
    assert!(!fx.orchestrator.contract_sessions.contains_key(STAGE));
    assert_eq!(fx.writer_records(), Vec::<String>::new());
    let signals = std::fs::read_dir(fx.work.join("signals")).unwrap().count();
    assert_eq!(signals, 1, "only the stage session's signal is left");
    assert_eq!(attempts_spent(&fx.work, STAGE).unwrap(), 1);
}

#[test]
#[serial]
fn a_writer_that_never_starts_reaches_human_review() {
    let _failing = FailingLaunch::of(AgentKind::Contract);
    let mut fx = Fixture::started();

    for spent in 2..=MAX_CONTRACT_RESPAWNS {
        fx.orchestrator.respawn_missing_writers();
        assert_eq!(attempts_spent(&fx.work, STAGE).unwrap(), spent);
        assert_eq!(fx.stage().status, StageStatus::Executing);
    }
    fx.orchestrator.respawn_missing_writers();

    let stage = fx.stage();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.session, None);
    assert_eq!(stage.unit_record.contract_session, None);
    assert_eq!(fx.writer_records(), Vec::<String>::new());
}

/// A replacement whose record cannot be written fails while the stage still
/// names the writer it was to replace.
#[test]
#[serial]
fn a_spent_budget_escalates_past_the_writer_that_was_to_be_replaced() {
    let (mut fx, _) = Fixture::running(StageStatus::Executing);
    fx.orchestrator
        .update_stage(STAGE, |stage| {
            stage.unit_record.contract_session = Some("session-ended".to_string());
            Ok(())
        })
        .unwrap();
    for _ in 0..MAX_CONTRACT_RESPAWNS {
        charge_contract_respawn(&fx.work, STAGE).unwrap();
    }

    fx.orchestrator
        .writer_launch_failed(STAGE, "session-never-named", "disk full");

    assert_eq!(fx.stage().status, StageStatus::NeedsHumanReview);
}

#[test]
#[serial]
fn stage_launch_failure_launches_no_writer() {
    let _failing = FailingLaunch::of(AgentKind::Implementation);
    let fx = Fixture::started();

    let stage = fx.stage();
    assert_eq!(stage.status, StageStatus::Blocked);
    assert_eq!(stage.unit_record.contract_session, None);
    assert_eq!(fx.writer_records(), Vec::<String>::new());
    assert_eq!(attempts_spent(&fx.work, STAGE).unwrap(), 0);
}

#[test]
#[serial]
fn an_unreadable_freeze_record_blocks_the_start() {
    let mut fx = Fixture::new();
    create_stage(&v2_stage(StageStatus::Queued, None), &fx.work).unwrap();
    write_test_freeze(&fx.work, STAGE, "session-writer");
    let record = fx.work.join("contracts").join(STAGE).join("freeze.json");
    std::fs::write(record, "not json").unwrap();

    fx.orchestrator.start_stage(STAGE).unwrap();

    let stage = fx.stage();
    assert_eq!(stage.status, StageStatus::Blocked);
    let evidence = stage.failure_info.unwrap().evidence.join("\n");
    assert!(
        evidence.contains("Failed to read the contract freeze record"),
        "{evidence}"
    );
    assert_eq!(stage.session, None);
}

#[test]
#[serial]
fn a_live_writer_is_tracked_and_not_doubled() {
    let (mut fx, implementer) = Fixture::running(StageStatus::Executing);
    let writer = recorded_session(&fx.work, SessionType::Contract);
    write_test_pid_identity(&fx.work, &writer, std::process::id()).unwrap();

    fx.orchestrator.respawn_missing_writers();

    let stage = fx.stage();
    assert_eq!(
        stage.unit_record.contract_session.as_ref(),
        Some(&writer.id)
    );
    assert_eq!(stage.session.as_ref(), Some(&implementer.id));
    let live = live_contract_session(&fx.orchestrator, STAGE).expect("the writer is tracked");
    assert_eq!(live.id, writer.id);
    assert_eq!(fx.writer_records(), vec![writer.id]);
    assert_eq!(attempts_spent(&fx.work, STAGE).unwrap(), 0);
}

#[test]
#[serial]
fn a_writer_too_young_to_judge_is_not_doubled() {
    let (mut fx, _) = Fixture::running(StageStatus::Executing);
    let writer = recorded_session(&fx.work, SessionType::Contract);

    fx.orchestrator.respawn_missing_writers();

    assert_eq!(fx.writer_records(), vec![writer.id]);
    assert_eq!(fx.stage().unit_record.contract_session, None);
}

#[test]
#[serial]
fn a_writer_launch_keeps_the_stage_sessions_recovery_signal() {
    let mut fx = Fixture::new();
    let recovery = format!("recovery-{STAGE}-0a1b2c3d-1700000000");
    let signal = fx.work.join("signals").join(format!("{recovery}.md"));
    std::fs::create_dir_all(signal.parent().unwrap()).unwrap();
    std::fs::write(&signal, "# Recovery Signal\n").unwrap();
    create_stage(&v2_stage(StageStatus::Queued, Some(&recovery)), &fx.work).unwrap();

    fx.orchestrator.start_stage(STAGE).unwrap();

    let stage = fx.stage();
    assert_eq!(stage.session, Some(recovery));
    assert_eq!(
        stage.unit_record.contract_session,
        fx.writer_records().pop()
    );
    assert!(stage.unit_record.contract_session.is_some());
    assert!(signal.is_file(), "the writer's launch removed the signal");
}

#[test]
#[serial]
fn a_missing_writer_of_a_waiting_stage_keeps_the_wait() {
    let (mut fx, implementer) = Fixture::running(StageStatus::WaitingForInput);
    let before = fx.stage();

    fx.orchestrator.respawn_missing_writers();

    let stage = fx.stage();
    assert!(stage.unit_record.contract_session.is_some());
    assert_eq!(stage.status, StageStatus::WaitingForInput);
    assert_eq!(stage.attempt_started_at, before.attempt_started_at);
    assert_eq!(stage.session, Some(implementer.id));
}

#[test]
#[serial]
fn a_stage_that_left_executing_gets_no_writer() {
    let (mut fx, _) = Fixture::running(StageStatus::NeedsAdjudication);
    let file = crate::fs::stage_files::find_stage_file(&fx.work.join("stages"), STAGE)
        .unwrap()
        .unwrap();
    let before = std::fs::read_to_string(&file).unwrap();

    fx.orchestrator.respawn_missing_writers();

    assert_eq!(fx.writer_records(), Vec::<String>::new());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
}

/// The stage can leave `Executing` after the launch was decided.
#[test]
#[serial]
fn a_writer_is_not_named_in_a_stage_that_stopped() {
    let (mut fx, _) = Fixture::running(StageStatus::NeedsAdjudication);
    let writer = recorded_session(&fx.work, SessionType::Contract);

    let marked = fx
        .orchestrator
        .mark_agent_executing(STAGE, &writer.id, AgentKind::Contract)
        .unwrap();

    assert!(marked.is_none());
    assert_eq!(fx.writer_records(), Vec::<String>::new());
    assert_eq!(fx.stage().unit_record.contract_session, None);
    assert_eq!(attempts_spent(&fx.work, STAGE).unwrap(), 0);
}

#[test]
#[serial]
fn a_held_admission_lock_defers_a_missing_writer_uncharged() {
    let (mut fx, _) = Fixture::running(StageStatus::Executing);
    let holder = crate::fs::stage_admission::lock(&fx.work, STAGE).unwrap();

    fx.orchestrator.respawn_missing_writers();
    assert_eq!(fx.writer_records(), Vec::<String>::new());
    assert_eq!(attempts_spent(&fx.work, STAGE).unwrap(), 0);

    drop(holder);
    fx.orchestrator.respawn_missing_writers();
    assert_eq!(fx.writer_records().len(), 1);
}

#[test]
#[serial]
fn retire_contract_session_clears_both_handles() {
    // The second pass is a restarted daemon: the stage names a writer no map holds.
    for tracked in [true, false] {
        let (mut fx, implementer) = Fixture::running(StageStatus::Executing);
        let writer = recorded_session(&fx.work, SessionType::Contract);
        fx.orchestrator
            .update_stage(STAGE, |stage| {
                stage.unit_record.contract_session = Some(writer.id.clone());
                Ok(())
            })
            .unwrap();
        if tracked {
            track_contract_session(&mut fx.orchestrator, STAGE, writer.clone());
            assert!(live_contract_session(&fx.orchestrator, STAGE).is_some());
        }

        retire_contract_session(&mut fx.orchestrator, STAGE).unwrap();

        assert!(live_contract_session(&fx.orchestrator, STAGE).is_none());
        assert!(!fx.orchestrator.contract_sessions.contains_key(STAGE));
        let stage = fx.stage();
        assert_eq!(stage.unit_record.contract_session, None);
        assert_eq!(stage.session, Some(implementer.id));
    }
}

/// A writer launch into a removed worktree is a failed launch: charged once,
/// with the stage and its session left alone.
#[test]
#[serial]
fn a_missing_worktree_charges_the_writer_and_blocks_nothing() {
    let (mut fx, implementer) = Fixture::running(StageStatus::Executing);
    let worktree = fx._temp.path().join(".worktrees").join(STAGE);
    std::fs::remove_dir_all(worktree).unwrap();

    fx.orchestrator.respawn_missing_writers();

    let stage = fx.stage();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session, Some(implementer.id));
    assert_eq!(fx.writer_records(), Vec::<String>::new());
    assert_eq!(attempts_spent(&fx.work, STAGE).unwrap(), 1);
}

#[test]
#[serial]
fn an_uncharged_launch_failure_still_clears_the_writer_slot() {
    let _failing = FailingLaunch::of(AgentKind::Contract);
    let (mut fx, _) = Fixture::running(StageStatus::Executing);
    let attempts = fx.work.join("contracts").join(STAGE).join("attempts");
    std::fs::create_dir_all(attempts.parent().unwrap()).unwrap();
    std::fs::write(attempts, "junk").unwrap();

    fx.orchestrator.respawn_missing_writers();

    assert_eq!(fx.writer_records(), Vec::<String>::new());
    assert_eq!(fx.stage().unit_record.contract_session, None);
}

#[test]
#[serial]
fn a_writer_is_not_readopted_by_a_stage_that_stopped() {
    let (mut fx, _) = Fixture::running(StageStatus::NeedsAdjudication);
    let writer = recorded_session(&fx.work, SessionType::Contract);

    fx.orchestrator.readopt_writer(STAGE, writer);

    assert_eq!(fx.stage().unit_record.contract_session, None);
    assert!(!fx.orchestrator.contract_sessions.contains_key(STAGE));
}

#[test]
#[serial]
fn a_manual_start_writes_the_signal_of_a_stage_without_units() {
    let mut fx = Fixture::new();
    let mut stage = v2_stage(StageStatus::Queued, None);
    stage.contracts.clear();
    stage.unit_record.units = serde_json::from_value(serde_json::json!([
        {"id": "w1-types", "lane": "codex terra", "owns": ["src/types.rs"],
         "brief": "docs/w1.md", "facts": {}}
    ]))
    .unwrap();
    create_stage(&stage, &fx.work).unwrap();
    fx.orchestrator.start_stage(STAGE).unwrap();

    let session = fx.stage().session.expect("the stage has a session");
    let path = fx.work.join("signals").join(format!("{session}.md"));
    let signal = std::fs::read_to_string(path).unwrap();
    for needle in ["## Units", "loom subagents watch --queue"] {
        assert!(!signal.contains(needle), "no queue is filled: {needle}");
    }
    assert_eq!(
        fx.stage().unit_record.units.len(),
        1,
        "the record keeps them"
    );
}

/// A queued stage with one codex unit whose recorded session is `session`.
fn queued_codex_unit_stage(session: &str) -> Stage {
    let mut stage = v2_stage(StageStatus::Queued, Some(session));
    stage.implementers = Implementers::new(vec![Implementer::Codex]);
    stage.unit_record.units = serde_json::from_value(serde_json::json!([
        {"id": "w1-types", "lane": "codex terra", "owns": ["src/types.rs"],
         "brief": "docs/w1.md", "facts": {}}
    ]))
    .unwrap();
    stage
}

/// `loom stage retry` cannot know the next run is manual, so its recovery
/// signal describes the unit queue; the manual spawn rewrites it.
#[test]
#[serial]
fn a_manual_start_rewrites_a_retry_signal_without_the_unit_queue() {
    let mut fx = Fixture::new();
    let recovery = format!("recovery-{STAGE}-0a1b2c3d-1700000000");
    let stage = queued_codex_unit_stage(&recovery);
    let mut content = RecoverySignalContent::for_manual(
        recovery.clone(),
        STAGE.to_string(),
        "session-before".to_string(),
        3,
    );
    let answer = "The operator answered:\n\n## Use the staging key\nsecond line";
    content.recovery_actions.insert(0, answer.to_string());
    let path = generate_recovery_signal(&content, &stage, &fx.work).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    assert!(written.contains("## Units"), "the retry saw the units");
    create_stage(&stage, &fx.work).unwrap();

    fx.orchestrator.start_stage(STAGE).unwrap();

    assert_eq!(fx.stage().session, Some(recovery));
    let signal = std::fs::read_to_string(&path).unwrap();
    for needle in [
        "## Units",
        "loom subagents watch --queue",
        "THE DAEMON STARTS",
        "units section of this signal",
        "Start your units",
    ] {
        assert!(!signal.contains(needle), "no queue is filled: {needle}");
    }
    let context = |text: &str| {
        text.split_once("## Worktree Context")
            .unwrap()
            .0
            .to_string()
    };
    assert_eq!(context(&signal), context(&written), "recovery context kept");
    for needle in [
        answer,
        "**Previous Session**: session-before",
        "**Recovery Attempt**: #3",
        "This stage has no unit queue: the Codex lane is not available",
    ] {
        assert!(signal.contains(needle), "missing {needle}");
    }
}
