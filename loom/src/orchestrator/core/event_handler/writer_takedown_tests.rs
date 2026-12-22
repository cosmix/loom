use std::ffi::OsString;
use std::fs;
use std::path::Path;

use serial_test::serial;
use tempfile::TempDir;

use super::tests::{orchestrator_for, recorded_session};
use super::{MonitorEvent, Orchestrator};
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::create_stage;
use crate::models::session::{Session, SessionExitReason, SessionStatus, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::models::worktree::Worktree;
use crate::orchestrator::monitor::events::CompletionEscalation;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::process::is_process_alive;
use crate::test_stand_in::{orphan, require_orphan_signals, Orphan};
use crate::verify::contracts::{store::attempts_spent, test_support::contract_stage};

const STAGE: &str = "test-stage";

struct LiveAgent {
    session: Session,
    process: Orphan,
}

impl LiveAgent {
    fn new(work: &Path, session: Session) -> Self {
        let process = orphan();
        write_test_pid_identity(work, &session, process.pid()).unwrap();
        Self { session, process }
    }

    fn id(&self) -> &str {
        &self.session.id
    }

    fn persisted(&self, work: &Path) -> Session {
        load_session_exact(work, self.id()).unwrap().unwrap()
    }

    fn is_alive(&self) -> bool {
        is_process_alive(self.process.pid())
    }
}

struct Fixture {
    orchestrator: Orchestrator,
    implementer: LiveAgent,
    writer: LiveAgent,
    temp: TempDir,
}

impl Fixture {
    fn new(status: StageStatus) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let work = temp.path().join("work");
        fs::create_dir(&work).unwrap();
        let implementer = LiveAgent::new(&work, recorded_session(&work));
        let mut writer = Session::new_contract(STAGE);
        writer.status = SessionStatus::Running;
        save_session(&writer, &work).unwrap();
        let writer = LiveAgent::new(&work, writer);

        let mut stage = Stage {
            status,
            working_dir: Some(".".to_string()),
            ..contract_stage(STAGE, implementer.id())
        };
        stage.unit_record.contract_session = Some(writer.id().to_string());
        create_stage(&stage, &work).unwrap();

        let mut orchestrator = orchestrator_for(&work, temp.path());
        orchestrator.graph.mark_executing(STAGE).unwrap();
        orchestrator
            .active_sessions
            .insert(STAGE.to_string(), implementer.session.clone());
        orchestrator
            .contract_sessions
            .insert(STAGE.to_string(), writer.session.clone());
        Self {
            orchestrator,
            implementer,
            writer,
            temp,
        }
    }

    fn work(&self) -> &Path {
        &self.orchestrator.config.work_dir
    }

    fn stage(&self) -> Stage {
        self.orchestrator.load_stage(STAGE).unwrap()
    }

    fn prepare_manual_respawn(&mut self) {
        let path = self.temp.path().join(".worktrees").join(STAGE);
        fs::create_dir_all(&path).unwrap();
        let worktree = Worktree::new(STAGE.to_string(), path, format!("loom/{STAGE}"));
        self.orchestrator
            .active_worktrees
            .insert(STAGE.to_string(), worktree);
        self.orchestrator.config.manual_mode = true;
    }

    fn write_ceiling_handoff(&self) {
        let handoffs = self.work().join("handoffs");
        fs::create_dir(&handoffs).unwrap();
        fs::write(
            handoffs.join("ceiling.md"),
            format!(
                "---\nsession_id: {}\nstage_id: {STAGE}\norigin: agent_ceiling\n---\n",
                self.writer.id()
            ),
        )
        .unwrap();
    }

    fn assert_implementer_running(&self, stage: &Stage) {
        assert_eq!(stage.status, StageStatus::Executing);
        assert_eq!(stage.session.as_deref(), Some(self.implementer.id()));
        assert_eq!(
            self.orchestrator.active_sessions[STAGE].id,
            self.implementer.id()
        );
        assert!(self.implementer.is_alive());
    }
}

struct HooksOverride(Option<OsString>);

impl HooksOverride {
    fn use_dir(path: &Path) -> Self {
        let original = std::env::var_os("LOOM_HOOKS_DIR");
        std::env::set_var("LOOM_HOOKS_DIR", path);
        Self(original)
    }
}

impl Drop for HooksOverride {
    fn drop(&mut self) {
        match &self.0 {
            Some(path) => std::env::set_var("LOOM_HOOKS_DIR", path),
            None => std::env::remove_var("LOOM_HOOKS_DIR"),
        }
    }
}

#[test]
fn a_stage_session_takedown_leaves_the_writer() {
    require_orphan_signals!();
    let mut fixture = Fixture::new(StageStatus::NeedsHandoff);

    fixture
        .orchestrator
        .on_needs_handoff(fixture.implementer.id(), STAGE)
        .unwrap();

    let stage = fixture.stage();
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.session.as_deref(), Some(fixture.implementer.id()));
    assert!(!fixture.implementer.is_alive());
    assert!(fixture.writer.is_alive());
    assert_eq!(
        fixture.writer.persisted(fixture.work()).status,
        SessionStatus::Running
    );
    assert_eq!(
        stage.unit_record.contract_session.as_deref(),
        Some(fixture.writer.id())
    );
    assert_eq!(
        fixture.orchestrator.contract_sessions[STAGE].id,
        fixture.writer.id()
    );
}

#[test]
fn a_parked_stage_keeps_no_writer() {
    require_orphan_signals!();
    let mut fixture = Fixture::new(StageStatus::NeedsHandoff);

    fixture
        .orchestrator
        .finish_handoff_and_park(
            STAGE,
            fixture.implementer.id(),
            "The stage stopped making progress".to_string(),
            SessionExitReason::Stalled,
        )
        .unwrap();

    let stage = fixture.stage();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.session, None);
    assert_eq!(stage.unit_record.contract_session, None);
    assert!(!fixture.orchestrator.contract_sessions.contains_key(STAGE));
    assert!(!fixture.implementer.is_alive());
    assert!(!fixture.writer.is_alive());
}

#[test]
#[serial]
fn a_writer_at_its_ceiling_is_continued_uncharged() {
    require_orphan_signals!();
    let mut fixture = Fixture::new(StageStatus::Executing);
    fixture.prepare_manual_respawn();
    let _hooks = HooksOverride::use_dir(fixture.temp.path());
    fixture.write_ceiling_handoff();

    let events = fixture.orchestrator.monitor.poll().unwrap();
    assert!(events.iter().any(|event| matches!(
        event,
        MonitorEvent::SessionNeedsHandoff { session_id, stage_id }
            if session_id == fixture.writer.id() && stage_id == STAGE
    )));
    fixture.orchestrator.handle_events(events).unwrap();

    let stage = fixture.stage();
    assert_eq!(stage.unit_record.contract_session, None);
    fixture.assert_implementer_running(&stage);
    assert!(!fixture.writer.is_alive());
    assert_eq!(
        fixture.writer.persisted(fixture.work()).exit_reason,
        Some(SessionExitReason::ContextCeiling)
    );
    assert_eq!(attempts_spent(fixture.work(), STAGE).unwrap(), 0);

    fixture.orchestrator.respawn_missing_writers();

    let stage = fixture.stage();
    let replacement = stage
        .unit_record
        .contract_session
        .as_deref()
        .expect("a new writer");
    assert_ne!(replacement, fixture.writer.id());
    assert_eq!(
        fixture.orchestrator.contract_sessions[STAGE].id,
        replacement
    );
    let session = load_session_exact(fixture.work(), replacement)
        .unwrap()
        .unwrap();
    assert_eq!(session.session_type, SessionType::Contract);
    fixture.assert_implementer_running(&stage);
    assert_eq!(attempts_spent(fixture.work(), STAGE).unwrap(), 0);
}

#[test]
fn a_verdict_retires_both_sessions() {
    require_orphan_signals!();
    let mut fixture = Fixture::new(StageStatus::NeedsAdjudication);

    let survivors = fixture
        .orchestrator
        .retire_stage_agents(STAGE, StageStatus::NeedsAdjudication)
        .unwrap();

    assert!(survivors.is_empty());
    assert!(!fixture.implementer.is_alive());
    assert!(!fixture.writer.is_alive());
    let stage = fixture.stage();
    assert_eq!(stage.session, None);
    assert_eq!(stage.unit_record.contract_session, None);
}

const PARK_REASON: &str = "The stage stopped making progress";

fn park(fixture: &mut Fixture) -> anyhow::Result<()> {
    fixture.orchestrator.finish_handoff_and_park(
        STAGE,
        fixture.implementer.id(),
        PARK_REASON.to_string(),
        SessionExitReason::Stalled,
    )
}

/// The retry the monitor raises every tick while a stage is `NeedsHandoff`.
fn retry_handoff(fixture: &mut Fixture) {
    fixture
        .orchestrator
        .on_needs_handoff(fixture.implementer.id(), STAGE)
        .unwrap();
}

fn assert_parked_for_review(fixture: &Fixture) {
    let stage = fixture.stage();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(stage.review_reason.as_deref(), Some(PARK_REASON));
    assert_eq!(stage.unit_record.contract_session, None);
    assert!(!fixture.writer.is_alive());
}

#[test]
fn a_park_deferred_by_a_surviving_writer_is_retried() {
    require_orphan_signals!();
    let mut fixture = Fixture::new(StageStatus::NeedsHandoff);
    let writer = &fixture.writer.session;
    let identity = format!("{}-{}.pid", writer.tracking_key, writer.id);
    fs::remove_file(fixture.work().join("pids").join(identity)).unwrap();

    park(&mut fixture).unwrap();
    assert_eq!(fixture.stage().status, StageStatus::NeedsHandoff);
    let writer = &fixture.writer;
    write_test_pid_identity(fixture.work(), &writer.session, writer.process.pid()).unwrap();
    retry_handoff(&mut fixture);

    assert_parked_for_review(&fixture);
}

#[test]
fn a_park_deferred_by_a_held_admission_lock_is_retried() {
    require_orphan_signals!();
    let mut fixture = Fixture::new(StageStatus::NeedsHandoff);
    let holder = crate::fs::stage_admission::lock(fixture.work(), STAGE).unwrap();

    park(&mut fixture).unwrap_err();
    assert_eq!(fixture.stage().status, StageStatus::NeedsHandoff);
    drop(holder);
    retry_handoff(&mut fixture);

    assert_parked_for_review(&fixture);
}

#[test]
fn a_completion_park_takes_the_writer_down() {
    require_orphan_signals!();
    let mut fixture = Fixture::new(StageStatus::Executing);

    fixture
        .orchestrator
        .on_completion_blocker(
            STAGE,
            fixture.implementer.id(),
            "0123456789abcdef",
            2,
            Some(CompletionEscalation::CapacityExhausted),
        )
        .unwrap();

    let stage = fixture.stage();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert!(!fixture.implementer.is_alive());
    assert!(!fixture.writer.is_alive());
    assert_eq!(stage.unit_record.contract_session, None);
    assert!(!fixture.orchestrator.contract_sessions.contains_key(STAGE));
}

fn kill_and_wait(agent: &LiveAgent) {
    let pid = nix::unistd::Pid::from_raw(i32::try_from(agent.process.pid()).unwrap());
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGKILL).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while agent.is_alive() {
        assert!(
            std::time::Instant::now() < deadline,
            "the writer did not exit"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn a_writer_that_exits_after_its_ceiling_handoff_is_continued_uncharged() {
    require_orphan_signals!();
    let mut fixture = Fixture::new(StageStatus::Executing);
    let events = fixture.orchestrator.monitor.poll().unwrap();
    fixture.orchestrator.handle_events(events).unwrap();
    fixture.write_ceiling_handoff();
    kill_and_wait(&fixture.writer);

    let events = fixture.orchestrator.monitor.poll().unwrap();
    assert!(!events
        .iter()
        .any(|event| matches!(event, MonitorEvent::ContractSessionEnded { .. })));
    fixture.orchestrator.handle_events(events).unwrap();

    let stage = fixture.stage();
    assert_eq!(stage.unit_record.contract_session, None);
    fixture.assert_implementer_running(&stage);
    assert_eq!(
        fixture.writer.persisted(fixture.work()).exit_reason,
        Some(SessionExitReason::ContextCeiling)
    );
    assert_eq!(attempts_spent(fixture.work(), STAGE).unwrap(), 0);
}

#[test]
fn a_writer_past_the_backstop_is_handed_off_alone() {
    require_orphan_signals!();
    let mut fixture = Fixture::new(StageStatus::Executing);

    fixture
        .orchestrator
        .handle_budget_exceeded(fixture.writer.id(), STAGE, 990_000, 800_000)
        .unwrap();

    let stage = fixture.stage();
    fixture.assert_implementer_running(&stage);
    assert!(!fixture.writer.is_alive());
    assert_eq!(stage.unit_record.contract_session, None);
    assert_eq!(attempts_spent(fixture.work(), STAGE).unwrap(), 0);
}
