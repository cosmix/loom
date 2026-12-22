//! Contracts of the paths that watch a stage's two agents, the stage session
//! and the contract writer beside it: a takedown of the stage session leaves
//! the writer, a coherence repair never names the writer as the stage's
//! session, a restarted daemon tracks each agent in its own slot, and a
//! silent writer ends alone.
//!
//! The orchestrator runs in manual mode, so a launch is a new session record
//! on disk. An agent is a stand-in process with a PID identity. A host that
//! refuses to signal one gives each agent an identity no kill acts on, and
//! every assertion on records, maps, events and the stage file still runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Duration, Utc};
use serial_test::serial;
use tempfile::TempDir;

use super::tests::{create_test_graph, handoff_work_dir, write_pid_file};
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::{create_stage, load_stage};
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::core::companion::track_contract_session;
use crate::orchestrator::core::{Orchestrator, OrchestratorConfig};
use crate::orchestrator::monitor::heartbeat::{write_heartbeat, Heartbeat};
use crate::orchestrator::monitor::MonitorEvent;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::process::is_process_alive;
use crate::test_stand_in::{orphan, skip_without_orphans, Orphan};
use crate::verify::contracts::store::{attempts_spent, load_freeze, spend_attempt};
use crate::verify::contracts::test_support::{contract_stage, contract_worktree_with};

const STAGE: &str = "test-stage";

/// A silence past the escalation line of a stage on the default budget, which
/// is three times 300 seconds.
const PAST_THE_LINE_SECS: i64 = 4_000;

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

/// What the scenario does with an agent, for a host that cannot signal one.
#[derive(Clone, Copy)]
enum Fate {
    /// Runs throughout: its identity reads as alive and no kill acts on it.
    Lives,
    /// Taken down: its identity reads as gone from the start.
    TakenDown,
}

/// A session with a `Running` record and the process behind it.
struct Agent {
    session: Session,
    process: Option<Orphan>,
}

impl Agent {
    fn start(work: &Path, kind: SessionType, created_at: DateTime<Utc>, fate: Fate) -> Self {
        let mut session = match kind {
            SessionType::Contract => Session::new_contract(STAGE),
            _ => {
                let mut session = Session::new();
                session.assign_to_stage(STAGE.to_string());
                session
            }
        };
        session.status = SessionStatus::Running;
        session.created_at = created_at;
        save_session(&session, work).unwrap();
        let process = if skip_without_orphans() {
            let start_time = matches!(fate, Fate::TakenDown).then_some(u64::MAX);
            write_pid_file(work, &session, start_time);
            None
        } else {
            let process = orphan();
            write_test_pid_identity(work, &session, process.pid()).unwrap();
            assert!(is_process_alive(process.pid()));
            Some(process)
        };
        Self { session, process }
    }

    fn id(&self) -> &str {
        &self.session.id
    }

    fn assert_running(&self, work: &Path, who: &str) {
        let record = load_session_exact(work, self.id()).unwrap().unwrap();
        assert_eq!(record.status, SessionStatus::Running, "{who}");
        if let Some(process) = &self.process {
            assert!(is_process_alive(process.pid()), "{who} must stay alive");
        }
    }

    fn assert_process_gone(&self, who: &str) {
        if let Some(process) = &self.process {
            assert!(!is_process_alive(process.pid()), "{who} must be gone");
        }
    }
}

/// A `.loom/work` with one version 2 standard stage, contracts declared and
/// nothing frozen.
struct Scene {
    temp: TempDir,
    work: PathBuf,
}

impl Scene {
    fn new() -> Self {
        let temp = handoff_work_dir();
        let work = temp.path().join(".loom").join("work");
        Self { temp, work }
    }

    fn agent(&self, kind: SessionType, fate: Fate) -> Agent {
        Agent::start(&self.work, kind, Utc::now(), fate)
    }

    fn write_stage(&self, status: StageStatus, session: &str, writer: &Agent) {
        let mut stage = contract_stage(STAGE, session);
        stage.status = status;
        stage.unit_record.contract_session = Some(writer.id().to_string());
        create_stage(&stage, &self.work).unwrap();
        assert!(load_freeze(&self.work, STAGE).unwrap().is_none());
    }

    /// A daemon that has just started: it tracks no session.
    fn orchestrator(&self) -> Orchestrator {
        let config = OrchestratorConfig {
            work_dir: self.work.clone(),
            repo_root: self.temp.path().to_path_buf(),
            enable_skill_routing: false,
            manual_mode: true,
            ..Default::default()
        };
        let mut orchestrator = Orchestrator::new(config, create_test_graph()).unwrap();
        orchestrator.graph.mark_executing(STAGE).unwrap();
        orchestrator
    }

    /// [`Self::orchestrator`] tracking both agents.
    fn tracking(&self, implementer: &Agent, writer: &Agent) -> Orchestrator {
        let mut orchestrator = self.orchestrator();
        orchestrator
            .active_sessions
            .insert(STAGE.to_string(), implementer.session.clone());
        track_contract_session(&mut orchestrator, STAGE, writer.session.clone());
        orchestrator
    }

    fn stage(&self) -> Stage {
        load_stage(STAGE, &self.work).unwrap()
    }

    fn named_writer(&self) -> Option<String> {
        self.stage().unit_record.contract_session
    }

    /// The kind of every session record on disk, by session id.
    fn records(&self) -> BTreeMap<String, SessionType> {
        std::fs::read_dir(self.work.join("sessions"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
            .map(|path| {
                let id = path.file_stem().unwrap().to_str().unwrap().to_string();
                let record = load_session_exact(&self.work, &id).unwrap().unwrap();
                (id, record.session_type)
            })
            .collect()
    }
}

#[test]
#[serial]
fn stage_session_takedown_leaves_the_writer() {
    let _hooks = HooksDirGuard::install();
    let scene = Scene::new();
    contract_worktree_with(scene.temp.path(), STAGE, &[]);
    let implementer = scene.agent(SessionType::Stage, Fate::TakenDown);
    let writer = scene.agent(SessionType::Contract, Fate::Lives);
    scene.write_stage(StageStatus::NeedsHandoff, implementer.id(), &writer);
    let mut orchestrator = scene.tracking(&implementer, &writer);

    orchestrator
        .on_needs_handoff(implementer.id(), STAGE)
        .unwrap();

    writer.assert_running(&scene.work, "the writer of a handed-off stage session");
    implementer.assert_process_gone("the handed-off stage session");
    assert_eq!(scene.stage().status, StageStatus::Queued);
    assert_eq!(scene.named_writer().as_deref(), Some(writer.id()));
    assert_eq!(orchestrator.contract_sessions[STAGE].id, writer.id());

    orchestrator.start_stage(STAGE).unwrap();

    let stage = scene.stage();
    assert_eq!(stage.status, StageStatus::Executing);
    let successor = stage.session.expect("the stage names its new session");
    assert_ne!(successor, implementer.id());
    let records = scene.records();
    assert_eq!(records[&successor], SessionType::Stage);
    assert_eq!(scene.named_writer().as_deref(), Some(writer.id()));
    let writers: Vec<&String> = records
        .iter()
        .filter(|(_, kind)| **kind == SessionType::Contract)
        .map(|(id, _)| id)
        .collect();
    assert_eq!(writers, [writer.id()], "no second writer starts");
    writer.assert_running(&scene.work, "the writer after the restart");
}

/// The writer is the only live agent: the stage has nobody to re-link to.
fn assert_blocked_beside_a_lone_writer() {
    let scene = Scene::new();
    let writer = scene.agent(SessionType::Contract, Fate::Lives);
    scene.write_stage(StageStatus::Executing, "session-without-record", &writer);
    let mut orchestrator = scene.orchestrator();

    orchestrator.reconcile_executing_stages();

    let stage = scene.stage();
    assert_ne!(stage.session.as_deref(), Some(writer.id()));
    assert_eq!(stage.status, StageStatus::Blocked);
    assert_eq!(stage.session, None);
    assert!(!orchestrator.active_sessions.contains_key(STAGE));
    writer.assert_running(&scene.work, "the writer of a blocked stage");
}

/// A live stage session is there to re-link to, older than the writer.
fn assert_relinked_to_the_stage_session() {
    let scene = Scene::new();
    let created_at = Utc::now() - Duration::minutes(5);
    let implementer = Agent::start(&scene.work, SessionType::Stage, created_at, Fate::Lives);
    let writer = scene.agent(SessionType::Contract, Fate::Lives);
    scene.write_stage(StageStatus::Executing, "session-without-record", &writer);
    let mut orchestrator = scene.orchestrator();

    orchestrator.reconcile_executing_stages();

    let stage = scene.stage();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session.as_deref(), Some(implementer.id()));
    assert_eq!(orchestrator.active_sessions[STAGE].id, implementer.id());
    assert_eq!(scene.named_writer().as_deref(), Some(writer.id()));
    implementer.assert_running(&scene.work, "the re-linked stage session");
    writer.assert_running(&scene.work, "the writer beside it");
}

#[test]
#[serial]
fn coherence_never_relinks_to_writer() {
    assert_blocked_beside_a_lone_writer();
    assert_relinked_to_the_stage_session();
}

#[test]
#[serial]
fn restart_readopts_both() {
    let _hooks = HooksDirGuard::install();
    let scene = Scene::new();
    contract_worktree_with(scene.temp.path(), STAGE, &[]);
    let implementer = scene.agent(SessionType::Stage, Fate::Lives);
    let writer = scene.agent(SessionType::Contract, Fate::Lives);
    scene.write_stage(StageStatus::Executing, implementer.id(), &writer);
    spend_attempt(&scene.work, STAGE).unwrap();
    let before = scene.records();
    let mut orchestrator = scene.orchestrator();
    let assert_each_in_its_slot = |orchestrator: &Orchestrator, when: &str| {
        let tracked = |session: &Session| session.id.clone();
        let stage_slot = orchestrator.active_sessions.get(STAGE).map(tracked);
        let writer_slot = orchestrator.contract_sessions.get(STAGE).map(tracked);
        assert_eq!(stage_slot.as_deref(), Some(implementer.id()), "{when}");
        assert_eq!(writer_slot.as_deref(), Some(writer.id()), "{when}");
        let stage = scene.stage();
        assert_eq!(stage.status, StageStatus::Executing, "{when}");
        assert_eq!(stage.session.as_deref(), Some(implementer.id()), "{when}");
        assert_eq!(scene.named_writer().as_deref(), Some(writer.id()), "{when}");
        assert_eq!(scene.records(), before, "{when}");
        assert_eq!(attempts_spent(&scene.work, STAGE).unwrap(), 1, "{when}");
    };

    orchestrator.recover_current_sessions().unwrap();
    assert_each_in_its_slot(&orchestrator, "right after the recovery");

    orchestrator.respawn_missing_writers();
    orchestrator.reconcile_executing_stages();
    assert_each_in_its_slot(&orchestrator, "after the first tick");
    implementer.assert_running(&scene.work, "the stage session");
    writer.assert_running(&scene.work, "the writer");
}

/// The stage session at work and a writer launched two hours ago whose own
/// heartbeat is `silent_secs` old.
fn beside_a_writer_silent_for(silent_secs: i64) -> (Scene, Agent, Agent) {
    let scene = Scene::new();
    let launched = Utc::now() - Duration::hours(2);
    let implementer = scene.agent(SessionType::Stage, Fate::Lives);
    let writer = Agent::start(&scene.work, SessionType::Contract, launched, Fate::Lives);
    scene.write_stage(StageStatus::Executing, implementer.id(), &writer);
    let heartbeat_of = |agent: &Agent| {
        Heartbeat::new(STAGE.to_string(), agent.id().to_string()).with_last_tool("Bash".to_string())
    };
    write_heartbeat(&scene.work, &heartbeat_of(&implementer)).unwrap();
    let mut heartbeat = heartbeat_of(&writer);
    heartbeat.timestamp = Utc::now() - Duration::seconds(silent_secs);
    heartbeat.progress_at = Some(heartbeat.timestamp);
    std::fs::write(
        scene.work.join(format!("heartbeat/{STAGE}.contract.json")),
        serde_json::to_string_pretty(&heartbeat).unwrap(),
    )
    .unwrap();
    (scene, implementer, writer)
}

/// The sessions one poll reports hung, after its events are handled.
fn poll_and_handle(orchestrator: &mut Orchestrator) -> Vec<String> {
    let events = orchestrator.monitor.poll().unwrap();
    let hung = events
        .iter()
        .filter_map(|event| match event {
            MonitorEvent::SessionHung { session_id, .. } => Some(session_id.clone()),
            _ => None,
        })
        .collect();
    orchestrator.handle_events(events).unwrap();
    hung
}

fn assert_stage_session_undisturbed(scene: &Scene, orchestrator: &Orchestrator, agent: &Agent) {
    let stage = scene.stage();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session.as_deref(), Some(agent.id()));
    assert_eq!(stage.stall_recoveries, 0);
    assert_eq!(orchestrator.active_sessions[STAGE].id, agent.id());
    agent.assert_running(&scene.work, "the stage session");
    let handoffs = std::fs::read_dir(scene.work.join("handoffs"))
        .map(|entries| entries.count())
        .unwrap_or(0);
    assert_eq!(handoffs, 0, "a writer's silence writes no handoff");
}

#[test]
#[serial]
fn hung_writer_routed_to_writer_path() {
    let (scene, implementer, writer) = beside_a_writer_silent_for(PAST_THE_LINE_SECS);
    let mut orchestrator = scene.tracking(&implementer, &writer);

    let hung = poll_and_handle(&mut orchestrator);

    assert_eq!(hung, [writer.id()], "the writer alone is reported hung");
    writer.assert_process_gone("a writer silent past the line");
    assert_stage_session_undisturbed(&scene, &orchestrator, &implementer);

    let (scene, implementer, writer) = beside_a_writer_silent_for(0);
    let mut orchestrator = scene.tracking(&implementer, &writer);

    let hung = poll_and_handle(&mut orchestrator);

    assert!(hung.is_empty(), "a working writer is not hung: {hung:?}");
    writer.assert_running(&scene.work, "a writer with a fresh heartbeat");
    assert_stage_session_undisturbed(&scene, &orchestrator, &implementer);
}
