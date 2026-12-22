//! A hung report acts on the session it names, even with both agents live.

use std::path::Path;

use super::super::super::recover_hung_tests::{report, BUDGET_SECS, ESCALATING_SILENCE_SECS};
use super::super::super::tests::orchestrator_for;
use super::*;
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::{create_stage, load_stage};
use crate::host_verify::store::load_current;
use crate::host_verify::submit::{submit, Submission, SubmitRequest};
use crate::host_verify::{new_job_id, test_jobs, JobKind, JobRecord, JobState};
use crate::models::session::Session;
use crate::models::stage::StageStatus;
#[cfg(target_os = "linux")]
use crate::orchestrator::monitor::heartbeat::Heartbeat;
use crate::orchestrator::monitor::MonitorEvent;
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::process::is_process_alive;
use crate::test_stand_in::{orphan, require_orphan_signals, Orphan};
use crate::verify::contracts::store::attempts_spent;
use crate::verify::contracts::test_support::contract;
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "test-stage";

fn running_pair(work: &Path) -> ((Session, Orphan), (Session, Orphan)) {
    let mut implementer = Session::new();
    implementer.assign_to_stage(STAGE.to_string());
    let implementer = start_agent(work, implementer);
    let writer = start_agent(work, Session::new_contract(STAGE));
    let mut stage = Stage {
        id: STAGE.to_string(),
        name: "Test Stage".to_string(),
        status: StageStatus::Executing,
        plan_version: 2,
        contracts: vec![contract()],
        session: Some(implementer.0.id.clone()),
        ..Stage::default()
    };
    stage.unit_record.contract_session = Some(writer.0.id.clone());
    create_stage(&stage, work).unwrap();
    (implementer, writer)
}

fn start_agent(work: &Path, mut session: Session) -> (Session, Orphan) {
    session.status = SessionStatus::Running;
    session.context_tokens = 1_000;
    let agent = orphan();
    save_session(&session, work).unwrap();
    write_test_pid_identity(work, &session, agent.pid()).unwrap();
    assert!(is_process_alive(agent.pid()));
    (session, agent)
}

fn track_agents(work: &Path, root: &Path, implementer: &Session, writer: &Session) -> Orchestrator {
    let mut orchestrator = orchestrator_for(work, root);
    orchestrator.graph.mark_executing(STAGE).unwrap();
    orchestrator
        .active_sessions
        .insert(STAGE.to_string(), implementer.clone());
    orchestrator
        .contract_sessions
        .insert(STAGE.to_string(), writer.clone());
    orchestrator
}

fn stage_jobs(work: &Path, implementer: &Session) -> (JobRecord, JobRecord) {
    let request = SubmitRequest {
        stage_id: STAGE,
        session_id: &implementer.id,
        request_id: "check-request",
        kind: JobKind::Check,
        head: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        tree_digest: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        cache: CachePolicy::Use,
        criteria: None,
    };
    let Submission::Queued(check) = submit(work, &request, Utc::now()).unwrap() else {
        panic!("expected a queued check");
    };
    let test = JobRecord {
        id: new_job_id(),
        kind: JobKind::Test,
        state: JobState::Running,
        head: String::new(),
        tree_digest: String::new(),
        requests: Vec::new(),
        ..check.clone()
    };
    test_jobs::save_record(work, &test).unwrap();
    (check, test)
}

#[test]
fn hung_writer_is_replaced_not_stage() {
    require_orphan_signals!();
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path();
    let ((implementer, stage_agent), (writer, writer_agent)) = running_pair(work);
    let (check, test) = stage_jobs(work, &implementer);
    let mut orchestrator = track_agents(work, temp.path(), &implementer, &writer);

    orchestrator
        .on_session_hung(report(&writer.id, ESCALATING_SILENCE_SECS))
        .unwrap();

    assert!(!is_process_alive(writer_agent.pid()));
    assert!(is_process_alive(stage_agent.pid()));
    let stage = load_stage(STAGE, work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session.as_ref(), Some(&implementer.id));
    assert_eq!(stage.stall_recoveries, 0);
    assert!(!work.join("handoffs").exists());
    let current_check = load_current(work, STAGE).unwrap().unwrap();
    assert_eq!(current_check.id, check.id);
    assert_eq!(current_check.state, JobState::Queued);
    let test_job = test_jobs::load_record(work, STAGE, &test.id)
        .unwrap()
        .unwrap();
    assert_eq!(test_job.state, JobState::Running);

    let stopped = load_session_exact(work, &writer.id).unwrap().unwrap();
    assert_eq!(stopped.status, SessionStatus::ContextExhausted);
    assert_eq!(stopped.exit_reason, Some(SessionExitReason::Stalled));
    assert_eq!(orchestrator.contract_sessions[STAGE].id, writer.id);
    assert_eq!(attempts_spent(work, STAGE).unwrap(), 0);
    assert!(orchestrator
        .monitor
        .poll()
        .unwrap()
        .iter()
        .any(|event| matches!(
            event,
            MonitorEvent::ContractSessionEnded { stage_id, session_id }
                if stage_id == STAGE && session_id == &writer.id
        )));
}

#[cfg(target_os = "linux")]
#[test]
fn a_writer_running_a_foreground_command_is_not_killed() {
    require_orphan_signals!();
    crate::test_stand_in::require_signals!();
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path();
    let ((implementer, _stage_agent), (mut writer, _writer_agent)) = running_pair(work);
    let mut agent = crate::test_stand_in::busy_agent();
    write_test_pid_identity(work, &writer, agent.id()).unwrap();
    // Only the writer's own heartbeat is recent enough for a hold.
    writer.created_at = Utc::now() - chrono::Duration::hours(1);
    save_session(&writer, work).unwrap();
    let mut heartbeat = Heartbeat::new(STAGE.to_string(), writer.id.clone());
    heartbeat.timestamp = Utc::now() - chrono::Duration::seconds(400);
    heartbeat.progress_at = Some(heartbeat.timestamp);
    let path = work.join(format!("heartbeat/{STAGE}.contract.json"));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, serde_json::to_vec(&heartbeat).unwrap()).unwrap();
    let mut orchestrator = track_agents(work, temp.path(), &implementer, &writer);

    orchestrator
        .on_session_hung(report(&writer.id, ESCALATING_SILENCE_SECS))
        .unwrap();

    assert!(agent.child().try_wait().unwrap().is_none());
    let current = load_session_exact(work, &writer.id).unwrap().unwrap();
    assert_eq!(current.status, SessionStatus::Running);
}

#[test]
fn a_hung_stage_session_leaves_the_writer_alone() {
    require_orphan_signals!();
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path();
    let ((implementer, stage_agent), (writer, writer_agent)) = running_pair(work);
    let mut orchestrator = track_agents(work, temp.path(), &implementer, &writer);

    orchestrator
        .on_session_hung(report(&implementer.id, ESCALATING_SILENCE_SECS))
        .unwrap();

    assert!(!is_process_alive(stage_agent.pid()));
    assert!(is_process_alive(writer_agent.pid()));
    let stage = load_stage(STAGE, work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.stall_recoveries, 1);
    assert_eq!(
        stage.unit_record.contract_session.as_ref(),
        Some(&writer.id)
    );
    assert_eq!(orchestrator.contract_sessions[STAGE].id, writer.id);
}

#[test]
fn a_writer_report_below_the_escalation_line_only_warns() {
    require_orphan_signals!();
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path();
    let ((implementer, stage_agent), (writer, writer_agent)) = running_pair(work);
    let mut orchestrator = track_agents(work, temp.path(), &implementer, &writer);

    orchestrator
        .on_session_hung(report(&writer.id, BUDGET_SECS + 10))
        .unwrap();

    assert!(is_process_alive(stage_agent.pid()));
    assert!(is_process_alive(writer_agent.pid()));
    let stage = load_stage(STAGE, work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.stall_recoveries, 0);
    assert_eq!(attempts_spent(work, STAGE).unwrap(), 0);
}
