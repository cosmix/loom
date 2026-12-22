//! The `dispute_refused_freezes` tick step: which refusals it files, when,
//! and what it does once the freeze-refusal budget is spent.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serial_test::serial;
use tempfile::TempDir;

use super::super::tests::{handoff_work_dir, orchestrator_for};
use super::*;
use crate::fs::session_files::save_session;
use crate::fs::stage_store::{create_stage, load_stage, update_stage};
use crate::models::session::{Session, SessionStatus};
use crate::orchestrator::coherence::live_worker_sessions;
use crate::orchestrator::monitor::heartbeat::{write_heartbeat, Heartbeat};
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::relay::ensure_dir_0700;
use crate::subagent_lifecycle::tests::append_idle_teammate;
use crate::verify::contracts::refusal::record;
use crate::verify::contracts::test_support::contract;

const STAGE: &str = "test-stage";

/// An auto-mode orchestrator over a v2 standard stage executing its
/// contract phase under the running writer `writer`, whose scratch
/// directory lives under `scratch_root`.
pub(super) struct Fixture {
    _temp: TempDir,
    pub(super) work: PathBuf,
    scratch_root: PathBuf,
    pub(super) writer: Session,
    orchestrator: Orchestrator,
}

pub(super) fn fixture() -> Fixture {
    let temp = handoff_work_dir();
    // Lifecycle evidence rejects a symlinked work dir; macOS temp dirs sit
    // under the `/var` -> `/private/var` symlink.
    let root = std::fs::canonicalize(temp.path()).unwrap();
    let work = root.join(".loom").join("work");
    let mut writer = Session::new_contract(STAGE);
    writer.status = SessionStatus::Running;
    save_session(&writer, &work).unwrap();
    let stage = Stage {
        id: STAGE.to_string(),
        name: "Test Stage".to_string(),
        status: StageStatus::Executing,
        session: Some(writer.id.clone()),
        working_dir: Some(".".to_string()),
        plan_version: 2,
        stage_type: StageType::Standard,
        contracts: vec![contract()],
        ..Stage::default()
    };
    create_stage(&stage, &work).unwrap();
    let mut orchestrator = orchestrator_for(&work, &root);
    orchestrator.graph.mark_executing(STAGE).unwrap();
    let scratch_root = root.join("scratch");
    // SAFETY: `getuid` has no preconditions and cannot fail.
    ensure_dir_0700(&scratch_root.join(&writer.id), unsafe { libc::getuid() }).unwrap();
    Fixture {
        _temp: temp,
        work,
        scratch_root,
        writer,
        orchestrator,
    }
}

impl Fixture {
    pub(super) fn tick_at(&mut self, now: SystemTime) {
        let root = self.scratch_root.clone();
        self.orchestrator
            .dispute_refused_freezes_at(Some(&root), now);
    }

    pub(super) fn tick(&mut self) {
        self.tick_at(SystemTime::now());
    }

    /// A tick once a refusal written now has been quiet long enough.
    pub(super) fn tick_after_quiet(&mut self) {
        self.tick_at(SystemTime::now() + Duration::from_secs(REFUSAL_QUIET_SECS + 1));
    }

    fn record(&self, session_id: &str) {
        let problems = vec!["src/lib.rs is not a contract file".to_string()];
        record_daemon_refusal(
            &self.work,
            STAGE,
            session_id,
            &problems,
            RefusalSource::Daemon,
        )
        .unwrap();
    }

    fn refuse_locally(&self) {
        let problems = vec!["tests/data.json is not matched by a harness glob".to_string()];
        record(&self.scratch_root.join(&self.writer.id), &problems).unwrap();
    }

    fn stage(&self) -> Stage {
        load_stage(STAGE, &self.work).unwrap()
    }

    fn requests(&self) -> Vec<PathBuf> {
        let dir = self.work.join("disputes").join(STAGE);
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        let mut requests: Vec<PathBuf> = entries
            .map(|entry| entry.unwrap().path().join("request.md"))
            .filter(|path| path.is_file())
            .collect();
        requests.sort();
        requests
    }

    pub(super) fn assert_nothing_filed(&self) {
        assert_eq!(self.stage().status, StageStatus::Executing);
        assert!(self.requests().is_empty(), "{:?}", self.requests());
    }

    pub(super) fn assert_filed_once(&self) -> String {
        assert_eq!(self.stage().status, StageStatus::NeedsAdjudication);
        let requests = self.requests();
        assert_eq!(requests.len(), 1, "{requests:?}");
        assert_eq!(daemon_refusal(&self.work, STAGE).unwrap(), None);
        std::fs::read_to_string(&requests[0]).unwrap()
    }
}
#[test]
#[serial]
fn a_daemon_record_is_filed_in_the_same_tick() {
    let mut fx = fixture();
    fx.record(&fx.writer.id);

    fx.tick();

    let request = fx.assert_filed_once();
    assert!(
        request.contains("src/lib.rs is not a contract file"),
        "{request}"
    );
    assert!(!request.contains(WRITER_PREFIX), "{request}");
    assert_eq!(fx.stage().tally.freeze_refusal_disputes, 1);
}
#[test]
#[serial]
fn a_record_for_another_session_is_dropped_and_nothing_is_filed() {
    let mut fx = fixture();
    fx.record("an-earlier-writer");

    fx.tick();

    fx.assert_nothing_filed();
    assert_eq!(daemon_refusal(&fx.work, STAGE).unwrap(), None);
}
#[test]
#[serial]
fn a_refused_freeze_of_the_companion_writer_is_filed() {
    let mut fx = fixture();
    let mut implementer = Session::new();
    implementer.assign_to_stage(STAGE.to_string());
    implementer.status = SessionStatus::Running;
    save_session(&implementer, &fx.work).unwrap();
    update_stage(STAGE, &fx.work, |stage| {
        stage.session = Some(implementer.id.clone());
        stage.unit_record.contract_session = Some(fx.writer.id.clone());
        Ok(())
    })
    .unwrap();

    fx.record(&implementer.id);
    fx.tick();
    fx.assert_nothing_filed();
    assert_eq!(daemon_refusal(&fx.work, STAGE).unwrap(), None);

    fx.record(&fx.writer.id);
    fx.tick();
    fx.assert_filed_once();
}
#[test]
#[serial]
fn a_local_refusal_is_filed_only_once_it_has_been_quiet() {
    let mut fx = fixture();
    fx.refuse_locally();

    fx.tick();
    fx.assert_nothing_filed();
    assert_eq!(daemon_refusal(&fx.work, STAGE).unwrap(), None);

    fx.tick_after_quiet();
    let request = fx.assert_filed_once();
    assert!(
        request.contains("writer-reported: tests/data.json is not matched"),
        "{request}"
    );
}
#[test]
#[serial]
fn a_local_refusal_waits_while_the_writer_still_heartbeats() {
    let mut fx = fixture();
    fx.refuse_locally();
    let mut heartbeat = Heartbeat::new(STAGE.to_string(), fx.writer.id.clone());
    heartbeat.timestamp = chrono::Utc::now() + chrono::Duration::seconds(300);
    write_heartbeat(&fx.work, &heartbeat).unwrap();

    fx.tick_after_quiet();

    fx.assert_nothing_filed();
}
#[test]
#[serial]
fn a_local_refusal_waits_while_the_writer_runs_a_subagent() {
    let mut fx = fixture();
    fx.refuse_locally();
    append_idle_teammate(&fx.work, STAGE, &fx.writer.id).unwrap();
    assert_eq!(
        Orchestrator::session_child_disposition_in(&fx.work, STAGE, &fx.writer.id),
        ChildDisposition::Active
    );

    fx.tick_after_quiet();

    fx.assert_nothing_filed();
}
#[test]
#[serial]
fn freeze_refusal_waits_for_a_native_worker() {
    let mut fx = fixture();
    fx.refuse_locally();
    crate::host_verify::submit::native_hold_tests::seed_owned(&fx.work, STAGE, &fx.writer.id);
    fx.tick_after_quiet();
    fx.assert_nothing_filed();
}

#[test]
#[serial]
fn a_stage_sessions_native_worker_does_not_hold_the_writers_refusal() {
    let mut fx = fixture();
    let mut implementer = Session::new();
    implementer.assign_to_stage(STAGE.to_string());
    implementer.status = SessionStatus::Running;
    save_session(&implementer, &fx.work).unwrap();
    update_stage(STAGE, &fx.work, |stage| {
        stage.session = Some(implementer.id.clone());
        stage.unit_record.contract_session = Some(fx.writer.id.clone());
        Ok(())
    })
    .unwrap();
    fx.refuse_locally();
    crate::host_verify::submit::native_hold_tests::seed_owned(&fx.work, STAGE, &implementer.id);
    assert_eq!(
        Orchestrator::session_child_disposition_in(&fx.work, STAGE, &implementer.id),
        ChildDisposition::Active,
        "the stage session is still held"
    );

    fx.tick_after_quiet();

    fx.assert_filed_once();
}

/// A local refusal whose writer's children cannot be told is not filed, and
/// the uncertainty is said once, not every tick; it is filed once they can.
#[test]
#[serial]
fn a_local_refusal_waits_while_the_writers_children_are_unknown() {
    let mut fx = fixture();
    fx.refuse_locally();
    // A complete line that is no lifecycle record corrupts the stage's journal.
    let journal = fx
        .work
        .join("subagents")
        .join(STAGE)
        .join("lifecycle.jsonl");
    std::fs::create_dir_all(journal.parent().unwrap()).unwrap();
    std::fs::write(&journal, "not a lifecycle record\n").unwrap();
    let key = format!("freeze-refusal-children:{STAGE}:{}", fx.writer.id);

    fx.tick_after_quiet();
    fx.tick_after_quiet();

    fx.assert_nothing_filed();
    assert_eq!(daemon_refusal(&fx.work, STAGE).unwrap(), None);
    assert!(fx.orchestrator.spool_drain_error_logged.contains(&key));

    std::fs::remove_file(&journal).unwrap();
    fx.tick_after_quiet();

    fx.assert_filed_once();
    assert!(!fx.orchestrator.spool_drain_error_logged.contains(&key));
}
#[test]
#[serial]
fn the_fourth_refusal_retires_the_writer_and_escalates() {
    crate::test_stand_in::require_orphan_signals!();
    let mut fx = fixture();
    update_stage(STAGE, &fx.work, |stage| {
        stage.tally.freeze_refusal_disputes = 3;
        Ok(())
    })
    .unwrap();
    // A real process only the retirement can take down, live before the tick.
    let writer = crate::test_stand_in::orphan();
    write_test_pid_identity(&fx.work, &fx.writer, writer.pid()).unwrap();
    let live = live_worker_sessions(&fx.work, &fx.stage()).unwrap();
    assert_eq!(live.len(), 1, "the writer is live before the tick");
    fx.record(&fx.writer.id);

    fx.tick();

    let stage = fx.stage();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert_eq!(
        stage.session, None,
        "the retirement released the writer's session"
    );
    assert!(
        !crate::process::is_process_alive(writer.pid()),
        "the retirement killed the writer"
    );
    let reason = stage.review_reason.clone().unwrap_or_default();
    assert!(reason.contains("loom stage human-review"), "{reason}");
    assert!(
        reason.contains("src/lib.rs is not a contract file"),
        "{reason}"
    );
    assert!(
        live_worker_sessions(&fx.work, &stage).unwrap().is_empty(),
        "human-review --approve requires the writer gone"
    );
    assert!(fx.requests().is_empty(), "no dispute is pending");
    assert_eq!(daemon_refusal(&fx.work, STAGE).unwrap(), None);
}

#[cfg(test)]
#[path = "freeze_refusal_retry_tests.rs"]
mod retry_tests;
