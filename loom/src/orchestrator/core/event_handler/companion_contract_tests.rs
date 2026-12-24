//! Contracts of the contract writer that runs beside its stage session: both
//! start with the stage, the freeze ends the writer alone, a writer that dies
//! unfrozen is replaced under the budget, and the writer owns its stage only
//! while the stage names it as its companion.
//!
//! The orchestrator runs in manual mode, so a spawn writes the session record
//! and the signal without launching a terminal: spawns are counted as records
//! on disk. A kill is observed through a real process where the host lets the
//! test signal one; elsewhere a session has no process identity and every
//! assertion on records, maps and the stage file still runs.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serial_test::serial;
use tempfile::TempDir;

use super::tests::{create_test_graph, handoff_work_dir};
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::{create_stage, load_stage, update_stage};
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{
    AcceptanceCriterion, Lane, Stage, StageStatus, StageType, UnitFacts, UnitSpec,
};
use crate::models::worktree::Worktree;
use crate::orchestrator::core::companion::{live_contract_session, track_contract_session};
use crate::orchestrator::core::{Orchestrator, OrchestratorConfig};
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::plan::schema::ContractSpec;
use crate::process::is_process_alive;
use crate::stage_service::ownership::session_owns_stage_as;
use crate::test_stand_in::{orphan, skip_without_orphans, Orphan};
use crate::verify::contracts::store::{attempts_spent, load_freeze, spend_attempt};
use crate::verify::contracts::test_support::{contract_worktree_with, write_test_freeze};

const STAGE: &str = "test-stage";
const BUDGET: u32 = 3;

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

/// What a plan for one ecosystem gives the stage.
struct Flavour {
    owned: &'static str,
    check: &'static str,
    runner: &'static str,
    contract_file: &'static str,
    base: &'static [(&'static str, &'static str)],
}

const PYTHON: Flavour = Flavour {
    owned: "src/store/load.py",
    check: "pytest",
    runner: "pytest",
    contract_file: "tests/test_load_contract.py",
    base: &[
        ("pyproject.toml", "[project]\nname = \"fx\"\n"),
        ("src/store/load.py", "def load():\n    return None\n"),
    ],
};

const TYPESCRIPT: Flavour = Flavour {
    owned: "web/src/lib/store.ts",
    check: "bunx vitest run",
    runner: "vitest",
    contract_file: "web/src/lib/store.contract.test.ts",
    base: &[
        ("web/package.json", "{\"name\": \"fx\"}\n"),
        ("web/src/lib/store.ts", "export const store = {};\n"),
    ],
};

/// A version 2 standard stage with one contract entry and one unit.
fn v2_stage(status: StageStatus, flavour: &Flavour) -> Stage {
    let mut stage = Stage {
        id: STAGE.to_string(),
        name: "Test Stage".to_string(),
        status,
        working_dir: Some(".".to_string()),
        plan_version: 2,
        stage_type: StageType::Standard,
        files: vec![flavour.owned.to_string()],
        contracts: vec![ContractSpec {
            id: "rejects-x".to_string(),
            file: flavour.contract_file.to_string(),
            test: Some("rejects_x".to_string()),
            runner: Some(flavour.runner.to_string()),
            cwd: None,
            scenario: "x arrives".to_string(),
            rejects: "accepting x".to_string(),
        }],
        ..Stage::default()
    };
    stage.unit_record.units = vec![UnitSpec {
        id: "store".to_string(),
        owns: vec![flavour.owned.to_string()],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: "doc/plans/briefs/store.md".to_string(),
        after: Vec::new(),
        lane: Lane::Haiku,
        effort: None,
        facts: UnitFacts::default(),
        check: vec![AcceptanceCriterion::Simple(flavour.check.to_string())],
        why: String::new(),
    }];
    stage
}

fn manual_orchestrator(work: &Path, repo_root: &Path) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: work.to_path_buf(),
        repo_root: repo_root.to_path_buf(),
        enable_skill_routing: false,
        manual_mode: true,
        ..Default::default()
    };
    Orchestrator::new(config, create_test_graph()).unwrap()
}

/// A session of `kind` for `stage_id`, recorded `Running`.
fn running_session(work: &Path, stage_id: &str, kind: SessionType) -> Session {
    let mut session = match kind {
        SessionType::Contract => Session::new_contract(stage_id),
        _ => {
            let mut session = Session::new();
            session.assign_to_stage(stage_id.to_string());
            session
        }
    };
    session.status = SessionStatus::Running;
    save_session(&session, work).unwrap();
    session
}

/// The ids of every session record on disk.
fn session_ids(work: &Path) -> BTreeSet<String> {
    std::fs::read_dir(work.join("sessions"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_string())
        .collect()
}

fn record(work: &Path, id: &str) -> Session {
    load_session_exact(work, id)
        .unwrap()
        .expect("the session has a record")
}

/// Both agents of a running stage: on disk, in their maps and in the stage
/// record.
struct Beside {
    temp: TempDir,
    work: PathBuf,
    orchestrator: Orchestrator,
    implementer: Session,
    writer: Session,
}

impl Beside {
    fn new(status: StageStatus, reason: Option<&str>) -> Self {
        let temp = handoff_work_dir();
        let work = temp.path().join(".loom").join("work");
        let implementer = running_session(&work, STAGE, SessionType::Stage);
        let writer = running_session(&work, STAGE, SessionType::Contract);
        let mut stage = v2_stage(status, &PYTHON);
        stage.review_reason = reason.map(str::to_string);
        stage.session = Some(implementer.id.clone());
        stage.unit_record.contract_session = Some(writer.id.clone());
        create_stage(&stage, &work).unwrap();

        let mut orchestrator = manual_orchestrator(&work, temp.path());
        orchestrator.graph.mark_executing(STAGE).unwrap();
        let path = temp.path().join(".worktrees").join(STAGE);
        std::fs::create_dir_all(&path).unwrap();
        orchestrator.active_worktrees.insert(
            STAGE.to_string(),
            Worktree::new(STAGE.to_string(), path, format!("loom/{STAGE}")),
        );
        orchestrator
            .active_sessions
            .insert(STAGE.to_string(), implementer.clone());
        track_contract_session(&mut orchestrator, STAGE, writer.clone());
        Self {
            temp,
            work,
            orchestrator,
            implementer,
            writer,
        }
    }

    /// Give `session` a stand-in process and its PID identity, or `None`
    /// where this host refuses to signal one.
    fn stand_in(&self, session: &Session) -> Option<Orphan> {
        if skip_without_orphans() {
            return None;
        }
        let process = orphan();
        write_test_pid_identity(&self.work, session, process.pid()).unwrap();
        assert!(is_process_alive(process.pid()));
        Some(process)
    }

    fn stage(&self) -> Stage {
        load_stage(STAGE, &self.work).unwrap()
    }

    /// The stage session is as it was: named, tracked, running, not killed.
    fn assert_implementer_untouched(&self, process: Option<&Orphan>) {
        let id = self.implementer.id.as_str();
        assert_eq!(self.stage().session.as_deref(), Some(id));
        assert_eq!(self.orchestrator.active_sessions[STAGE].id, id);
        assert_eq!(record(&self.work, id).status, SessionStatus::Running);
        if let Some(process) = process {
            assert!(
                is_process_alive(process.pid()),
                "the stage session must outlive its writer"
            );
        }
    }
}

fn assert_both_agents_start(flavour: &Flavour) {
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    contract_worktree_with(temp.path(), STAGE, flavour.base);
    create_stage(&v2_stage(StageStatus::Queued, flavour), &work).unwrap();
    assert!(load_freeze(&work, STAGE).unwrap().is_none());
    let mut orchestrator = manual_orchestrator(&work, temp.path());

    orchestrator.start_stage(STAGE).unwrap();

    let stage = load_stage(STAGE, &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    let implementer_id = stage.session.expect("the stage names its session");
    let writer_id = stage
        .unit_record
        .contract_session
        .expect("the stage names its contract writer");
    assert_eq!(
        session_ids(&work),
        BTreeSet::from([implementer_id.clone(), writer_id.clone()]),
        "one start writes exactly the two agents' records"
    );
    let implementer = record(&work, &implementer_id);
    let writer = record(&work, &writer_id);
    assert_eq!(implementer.session_type, SessionType::Stage);
    assert_eq!(writer.session_type, SessionType::Contract);
    assert!(
        implementer.created_at < writer.created_at,
        "the stage session launches first"
    );
    for id in [&implementer_id, &writer_id] {
        let signal = work.join("signals").join(format!("{id}.md"));
        assert!(signal.is_file(), "no signal for {id}");
    }
    assert_eq!(orchestrator.active_sessions[STAGE].id, implementer_id);
    assert_eq!(orchestrator.contract_sessions[STAGE].id, writer_id);
    let live = live_contract_session(&orchestrator, STAGE).expect("the writer is live");
    assert_eq!(live.id, writer_id);
}

#[test]
#[serial]
fn stage_session_starts_with_writer() {
    let _hooks = HooksDirGuard::install();
    for flavour in [PYTHON, TYPESCRIPT] {
        assert_both_agents_start(&flavour);
    }
}

#[test]
#[serial]
fn freeze_retires_writer_only() {
    let _hooks = HooksDirGuard::install();
    for (status, reason) in [
        (StageStatus::Executing, None),
        (StageStatus::WaitingForInput, Some("which port?")),
    ] {
        let mut beside = Beside::new(status.clone(), reason);
        let implementer_process = beside.stand_in(&beside.implementer);
        let writer_process = beside.stand_in(&beside.writer);
        write_test_freeze(&beside.work, STAGE, &beside.writer.id);
        let before = session_ids(&beside.work);

        beside
            .orchestrator
            .on_contract_phase_finished(STAGE, &beside.writer.id)
            .unwrap();

        if let Some(process) = &writer_process {
            assert!(
                !is_process_alive(process.pid()),
                "the freeze ends the writer's process"
            );
        }
        let writer = record(&beside.work, &beside.writer.id);
        assert!(writer.status.is_terminal(), "{:?}", writer.status);
        let stage = beside.stage();
        assert_eq!(stage.unit_record.contract_session, None);
        assert!(live_contract_session(&beside.orchestrator, STAGE).is_none());
        assert!(!beside.orchestrator.contract_sessions.contains_key(STAGE));
        beside.assert_implementer_untouched(implementer_process.as_ref());
        assert_eq!(stage.status, status, "the freeze moves no stage");
        assert_eq!(stage.review_reason.as_deref(), reason);
        assert_eq!(session_ids(&beside.work), before, "the freeze spawns none");
    }
}

/// End the writer's record, as its exit leaves it.
fn end_writer(beside: &Beside) {
    let mut ended = beside.writer.clone();
    ended.status = SessionStatus::Crashed;
    save_session(&ended, &beside.work).unwrap();
}

fn assert_replaced_under_budget() {
    let mut beside = Beside::new(StageStatus::Executing, None);
    let process = beside.stand_in(&beside.implementer);
    end_writer(&beside);
    let before = session_ids(&beside.work);

    beside
        .orchestrator
        .on_contract_session_ended(STAGE, &beside.writer.id)
        .unwrap();

    let after = session_ids(&beside.work);
    let added: Vec<&String> = after.difference(&before).collect();
    assert_eq!(added.len(), 1, "one replacement, got {added:?}");
    let replacement = record(&beside.work, added[0]);
    assert_eq!(replacement.session_type, SessionType::Contract);
    let stage = beside.stage();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(
        stage.unit_record.contract_session.as_ref(),
        Some(&replacement.id)
    );
    let live = live_contract_session(&beside.orchestrator, STAGE).expect("a live writer");
    assert_eq!(live.id, replacement.id);
    beside.assert_implementer_untouched(process.as_ref());
    assert_eq!(attempts_spent(&beside.work, STAGE).unwrap(), 1);
}

fn assert_spent_budget_ends_both() {
    let mut beside = Beside::new(StageStatus::Executing, None);
    let process = beside.stand_in(&beside.implementer);
    end_writer(&beside);
    for _ in 0..BUDGET {
        spend_attempt(&beside.work, STAGE).unwrap();
    }
    let before = session_ids(&beside.work);

    beside
        .orchestrator
        .on_contract_session_ended(STAGE, &beside.writer.id)
        .unwrap();

    let stage = beside.stage();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.session, None);
    assert_eq!(stage.unit_record.contract_session, None);
    assert_eq!(session_ids(&beside.work), before, "no replacement is left");
    assert!(!beside.orchestrator.active_sessions.contains_key(STAGE));
    assert!(!beside.orchestrator.contract_sessions.contains_key(STAGE));
    assert_eq!(attempts_spent(&beside.work, STAGE).unwrap(), BUDGET);
    if let Some(process) = &process {
        assert!(
            !is_process_alive(process.pid()),
            "a spent budget leaves no stage session running"
        );
    }
    assert!(beside.temp.path().join(".worktrees").join(STAGE).is_dir());
}

#[test]
#[serial]
fn dead_unfrozen_writer_replaced() {
    let _hooks = HooksDirGuard::install();
    assert_replaced_under_budget();
    assert_spent_budget_ends_both();
}

#[test]
fn writer_owns_freeze_only_as_companion() {
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom").join("work");
    let implementer = running_session(&work, STAGE, SessionType::Stage);
    let writer = running_session(&work, STAGE, SessionType::Contract);
    let foreign = running_session(&work, "other-stage", SessionType::Contract);
    let mut stage = v2_stage(StageStatus::Executing, &TYPESCRIPT);
    stage.session = Some(implementer.id.clone());
    stage.unit_record.contract_session = Some(writer.id.clone());
    create_stage(&stage, &work).unwrap();
    let owns = |session: &Session, kind: SessionType| {
        session_owns_stage_as(&work, STAGE, &session.id, &[kind]).is_ok()
    };
    let name_writer = |id: Option<&str>| {
        update_stage(STAGE, &work, |stage| {
            stage.unit_record.contract_session = id.map(str::to_string);
            Ok(())
        })
        .unwrap();
    };

    assert!(owns(&writer, SessionType::Contract));
    assert!(!owns(&writer, SessionType::Stage));
    assert!(owns(&implementer, SessionType::Stage));
    assert!(!owns(&implementer, SessionType::Contract));

    name_writer(Some(&foreign.id));
    assert!(
        !owns(&foreign, SessionType::Contract),
        "a writer recorded for another stage owns nothing here"
    );

    name_writer(None);
    for kind in [
        SessionType::Stage,
        SessionType::Merge,
        SessionType::Knowledge,
        SessionType::Adjudication,
        SessionType::Contract,
    ] {
        assert!(!owns(&writer, kind), "a retired writer owns nothing");
    }
}
