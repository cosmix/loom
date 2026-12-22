//! Stage/session change detection and the context-band events.

use std::path::Path;
use std::sync::Arc;

use chrono::{Duration, Utc};

use crate::fs::session_files::save_session;
use crate::fs::stage_store::{save_stage, update_stage};
use crate::models::constants::DEFAULT_CONTEXT_CEILING_TOKENS;
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::liveness::LivenessService;
use crate::orchestrator::monitor::detection::Detection;
use crate::orchestrator::monitor::handlers::Handlers;
use crate::orchestrator::monitor::heartbeat::{write_heartbeat, Heartbeat, HeartbeatWatcher};
use crate::orchestrator::monitor::{Monitor, MonitorConfig, MonitorEvent};
use crate::orchestrator::terminal::{launch::write_test_pid_identity, TmuxBackend};
use crate::verify::contracts::test_support::write_test_freeze;

fn stage_and_writer() -> (Stage, Session) {
    let mut stage = Stage::new("stage-1".to_string(), None);
    stage.id = "stage-1".to_string();
    stage.status = StageStatus::Executing;
    stage.plan_version = 2;
    let mut writer = Session::new_contract(&stage.id);
    writer.status = SessionStatus::Running;
    stage.unit_record.contract_session = Some(writer.id.clone());
    (stage, writer)
}

#[test]
fn a_terminal_writer_named_by_contract_session_raises_session_ended() {
    for status in [StageStatus::Executing, StageStatus::WaitingForInput] {
        let temp = tempfile::tempdir().unwrap();
        let config = MonitorConfig {
            work_dir: temp.path().to_path_buf(),
            ..Default::default()
        };
        let handlers = Handlers::new(config, None);
        let mut detection = Detection::new();
        let (mut stage, mut writer) = stage_and_writer();
        stage.status = status;
        stage.session = Some("implementer".to_string());
        writer.status = SessionStatus::ContextExhausted;
        let sessions = [writer];
        let writer_id = &sessions[0].id;

        assert!(matches!(
            detection.detect_session_changes(&sessions, &[stage.clone()], &handlers).as_slice(),
            [MonitorEvent::ContractSessionEnded { stage_id, session_id }]
                if stage_id == &stage.id && session_id == writer_id
        ));
        let mut stale = stage.clone();
        stale.unit_record.contract_session = Some("replacement".to_string());
        assert!(detection
            .detect_session_changes(&sessions, &[stale], &handlers)
            .is_empty());

        write_test_freeze(temp.path(), &stage.id, writer_id);
        let expected_stage = stage.id.clone();
        assert!(matches!(
            detection.detect_session_changes(&sessions, &[stage], &handlers).as_slice(),
            [MonitorEvent::ContractPhaseFinished { stage_id, session_id }]
                if stage_id == &expected_stage && session_id == writer_id
        ));
    }
}

fn monitor_with_live_pair(work: &Path) -> (Monitor, Stage, Session) {
    let (mut stage, mut writer) = stage_and_writer();
    let mut implementer = Session::new();
    implementer.assign_to_stage(stage.id.clone());
    implementer.status = SessionStatus::Running;
    stage.session = Some(implementer.id.clone());
    stage.subagent_timeout_secs = Some(60);
    writer.created_at = Utc::now() - Duration::minutes(10);
    save_stage(&stage, work).unwrap();
    for session in [&implementer, &writer] {
        save_session(session, work).unwrap();
        write_test_pid_identity(work, session, std::process::id()).unwrap();
    }
    write_heartbeat(work, &Heartbeat::new(stage.id.clone(), implementer.id)).unwrap();
    let mut monitor = Monitor::new(MonitorConfig {
        work_dir: work.to_path_buf(),
        ..Default::default()
    });
    monitor.set_liveness(LivenessService::new(Arc::new(TmuxBackend::new(
        work.to_path_buf(),
    ))));
    (monitor, stage, writer)
}

fn hung_session_ids(monitor: &mut Monitor) -> Vec<String> {
    monitor
        .poll()
        .unwrap()
        .into_iter()
        .filter_map(|event| match event {
            MonitorEvent::SessionHung { session_id, .. } => Some(session_id),
            _ => None,
        })
        .collect()
}

#[test]
fn a_silent_writer_is_reported_from_its_own_heartbeat() {
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path();
    let (mut monitor, stage, writer) = monitor_with_live_pair(work);
    let path = work.join("heartbeat/stage-1.contract.json");
    let fresh = Heartbeat::new(stage.id.clone(), writer.id.clone());
    let mut stale = fresh.clone();
    stale.timestamp -= Duration::minutes(4);
    stale.progress_at = Some(stale.timestamp);
    monitor.heartbeat_watcher = HeartbeatWatcher::with_now(Utc::now());

    std::fs::write(&path, serde_json::to_vec(&stale).unwrap()).unwrap();
    assert_eq!(hung_session_ids(&mut monitor), vec![writer.id.clone()]);
    let (warned, escalated) = monitor.detection.hung_latches();
    assert_eq!(
        warned,
        &std::collections::HashSet::from([writer.id.clone()])
    );
    assert_eq!(escalated, warned);

    std::fs::write(&path, serde_json::to_vec(&fresh).unwrap()).unwrap();
    assert!(hung_session_ids(&mut monitor).is_empty());
    assert!(monitor.detection.hung_latches().0.is_empty());

    let marker = work.join("contracts/stage-1/writer-waiting");
    std::fs::create_dir_all(marker.parent().unwrap()).unwrap();
    std::fs::write(marker, &writer.id).unwrap();
    std::fs::write(path, serde_json::to_vec(&stale).unwrap()).unwrap();
    assert!(hung_session_ids(&mut monitor).is_empty());
}

#[cfg(target_os = "linux")]
#[test]
fn a_writer_running_a_foreground_command_is_not_escalated() {
    crate::test_stand_in::require_signals!();
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path();
    let (mut monitor, stage, writer) = monitor_with_live_pair(work);
    let agent = crate::test_stand_in::busy_agent();
    write_test_pid_identity(work, &writer, agent.id()).unwrap();
    let start = Utc::now();
    let mut stale = Heartbeat::new(stage.id.clone(), writer.id.clone());
    stale.timestamp = start - Duration::seconds(70);
    stale.progress_at = Some(stale.timestamp);
    let path = work.join("heartbeat/stage-1.contract.json");
    std::fs::write(path, serde_json::to_vec(&stale).unwrap()).unwrap();

    monitor.heartbeat_watcher = HeartbeatWatcher::with_now(start);
    assert_eq!(hung_session_ids(&mut monitor), vec![writer.id.clone()]);
    std::thread::sleep(std::time::Duration::from_millis(300));
    monitor.heartbeat_watcher = HeartbeatWatcher::with_now(start + Duration::seconds(130));

    // The implementer's own heartbeat has aged on this clock too.
    assert!(!hung_session_ids(&mut monitor).contains(&writer.id));
    assert!(!monitor.detection.hung_latches().1.contains(&writer.id));
}

#[test]
fn a_completion_blocker_does_not_swallow_the_writers_silence() {
    let temp = tempfile::tempdir().unwrap();
    let work = temp.path();
    let (mut monitor, stage, writer) = monitor_with_live_pair(work);
    update_stage(&stage.id, work, |stage| {
        stage.retry.failed_runs = u32::MAX;
        Ok(())
    })
    .unwrap();

    assert_eq!(hung_session_ids(&mut monitor), vec![writer.id]);
}

#[test]
fn a_writer_is_held_to_its_ceiling_while_the_stage_waits_for_input() {
    let temp = tempfile::tempdir().unwrap();
    let config = MonitorConfig {
        work_dir: temp.path().to_path_buf(),
        ..Default::default()
    };
    let handlers = Handlers::new(config, None);
    let mut detection = Detection::new();
    let (mut stage, mut writer) = stage_and_writer();
    stage.status = StageStatus::WaitingForInput;
    stage.session = Some("implementer".to_string());
    writer.context_tokens = DEFAULT_CONTEXT_CEILING_TOKENS * 2;
    write_ceiling_handoff(temp.path(), &writer);

    let events = detection.detect_session_changes(&[writer.clone()], &[stage], &handlers);

    assert!(events.iter().any(|event| matches!(
        event,
        MonitorEvent::SessionNeedsHandoff { session_id, .. } if session_id == &writer.id
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        MonitorEvent::BudgetExceeded { session_id, .. } if session_id == &writer.id
    )));
}

/// The handoff stands until it is acted on: a takedown deferred past the exit
/// must not turn into a charged replacement.
#[test]
fn an_ended_writer_with_a_ceiling_handoff_is_never_reported_as_ended() {
    let temp = tempfile::tempdir().unwrap();
    let config = MonitorConfig {
        work_dir: temp.path().to_path_buf(),
        ..Default::default()
    };
    let handlers = Handlers::new(config, None);
    let mut detection = Detection::new();
    let (mut stage, mut writer) = stage_and_writer();
    stage.session = Some("implementer".to_string());
    writer.status = SessionStatus::ContextExhausted;
    write_ceiling_handoff(temp.path(), &writer);

    let events = detection.detect_session_changes(&[writer.clone()], &[stage], &handlers);

    assert!(matches!(
        events.as_slice(),
        [MonitorEvent::SessionNeedsHandoff { session_id, .. }] if session_id == &writer.id
    ));
}

fn write_ceiling_handoff(work: &Path, writer: &Session) {
    let handoffs = work.join("handoffs");
    std::fs::create_dir_all(&handoffs).unwrap();
    std::fs::write(
        handoffs.join("ceiling.md"),
        format!(
            "---\nsession_id: {}\nstage_id: stage-1\norigin: agent_ceiling\n---\n",
            writer.id
        ),
    )
    .unwrap();
}

#[test]
fn test_detect_stage_completion() {
    let mut detection = Detection::new();

    let mut stage = Stage::new("test".to_string(), Some("Test stage".to_string()));
    stage.id = "stage-1".to_string();
    stage.status = StageStatus::Executing;

    // First poll - stage appears as Executing (no previous state, no event)
    let events = detection.detect_stage_changes(&[stage.clone()]);
    assert_eq!(events.len(), 0);

    // Stage completes - should generate StageCompleted event
    stage.status = StageStatus::Completed;
    let events = detection.detect_stage_changes(&[stage]);
    assert_eq!(events.len(), 1);

    if let MonitorEvent::StageCompleted { stage_id } = &events[0] {
        assert_eq!(stage_id, "stage-1");
    } else {
        panic!("Expected StageCompleted event");
    }
}

#[test]
fn test_detect_session_crash() {
    use tempfile::TempDir;

    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().to_path_buf();

    let config = MonitorConfig {
        work_dir,
        ..Default::default()
    };
    let handlers = Handlers::new(config, None);
    let mut detection = Detection::new();

    let mut session = Session::new();
    session.id = "session-1".to_string();
    session.status = SessionStatus::Spawning;

    let events = detection.detect_session_changes(&[session.clone()], &[], &handlers);
    assert_eq!(events.len(), 0);

    session.status = SessionStatus::Crashed;
    let events = detection.detect_session_changes(&[session], &[], &handlers);
    assert_eq!(events.len(), 1);

    if let MonitorEvent::SessionCrashed {
        session_id,
        stage_id,
        crash_report_path: _,
    } = &events[0]
    {
        assert_eq!(session_id, "session-1");
        assert_eq!(stage_id, &None);
    } else {
        panic!("Expected SessionCrashed event");
    }
}

#[test]
fn test_detect_context_warning() {
    use tempfile::TempDir;

    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().to_path_buf();

    let config = MonitorConfig {
        work_dir,
        ..Default::default()
    };
    let handlers = Handlers::new(config, None);
    let mut detection = Detection::new();

    let mut session = Session::new();
    session.id = "session-1".to_string();
    session.status = SessionStatus::Running;
    // Fractions of the default ceiling, computed from it: written as absolute
    // token counts they silently changed band when the default moved.
    let green = DEFAULT_CONTEXT_CEILING_TOKENS / 3;
    let yellow = DEFAULT_CONTEXT_CEILING_TOKENS / 100 * 70;
    session.context_tokens = green;

    detection.detect_session_changes(&[session.clone()], &[], &handlers);

    session.context_tokens = yellow; // 70% of the default ceiling - Yellow
    let events = detection.detect_session_changes(&[session], &[], &handlers);
    assert_eq!(events.len(), 1);

    if let MonitorEvent::SessionContextWarning {
        session_id,
        context_tokens,
        ceiling_tokens,
    } = &events[0]
    {
        assert_eq!(session_id, "session-1");
        assert_eq!(*context_tokens, yellow);
        assert_eq!(*ceiling_tokens, DEFAULT_CONTEXT_CEILING_TOKENS);
    } else {
        panic!("Expected SessionContextWarning event");
    }
}

#[test]
fn test_detect_context_critical() {
    use tempfile::TempDir;

    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().to_path_buf();

    let config = MonitorConfig {
        work_dir,
        ..Default::default()
    };
    let handlers = Handlers::new(config, None);
    let mut detection = Detection::new();

    let mut session = Session::new();
    session.id = "session-1".to_string();
    session.status = SessionStatus::Running;
    let green = DEFAULT_CONTEXT_CEILING_TOKENS / 3;
    let red = DEFAULT_CONTEXT_CEILING_TOKENS / 100 * 93;
    session.context_tokens = green;

    detection.detect_session_changes(&[session.clone()], &[], &handlers);

    session.context_tokens = red; // 93% of the default ceiling - Red
    let events = detection.detect_session_changes(&[session], &[], &handlers);
    assert_eq!(events.len(), 1);

    if let MonitorEvent::SessionContextCritical {
        session_id,
        context_tokens,
        ceiling_tokens,
    } = &events[0]
    {
        assert_eq!(session_id, "session-1");
        assert_eq!(*context_tokens, red);
        assert_eq!(*ceiling_tokens, DEFAULT_CONTEXT_CEILING_TOKENS);
    } else {
        panic!("Expected SessionContextCritical event");
    }
}

#[test]
fn test_stage_blocked_event() {
    let mut detection = Detection::new();

    let mut stage = Stage::new("test".to_string(), Some("Test stage".to_string()));
    stage.id = "stage-1".to_string();
    stage.status = StageStatus::Executing;

    detection.detect_stage_changes(&[stage.clone()]);

    stage.status = StageStatus::Blocked;
    stage.close_reason = Some("Dependency failed".to_string());

    let events = detection.detect_stage_changes(&[stage]);
    assert_eq!(events.len(), 1);

    if let MonitorEvent::StageBlocked { stage_id, reason } = &events[0] {
        assert_eq!(stage_id, "stage-1");
        assert_eq!(reason, "Dependency failed");
    } else {
        panic!("Expected StageBlocked event");
    }
}

#[test]
fn test_session_needs_handoff_event() {
    let mut detection = Detection::new();

    let mut stage = Stage::new("test".to_string(), Some("Test stage".to_string()));
    stage.id = "stage-1".to_string();
    stage.status = StageStatus::Executing;
    stage.session = Some("session-1".to_string());

    detection.detect_stage_changes(&[stage.clone()]);

    stage.status = StageStatus::NeedsHandoff;

    let events = detection.detect_stage_changes(&[stage.clone()]);
    assert_eq!(events.len(), 1);

    if let MonitorEvent::SessionNeedsHandoff {
        session_id,
        stage_id,
    } = &events[0]
    {
        assert_eq!(session_id, "session-1");
        assert_eq!(stage_id, "stage-1");
    } else {
        panic!("Expected SessionNeedsHandoff event");
    }

    // Handoff remains level-triggered until the handler proves takedown and
    // re-queues the stage. A transient fail-closed error must not latch it.
    let retry_events = detection.detect_stage_changes(&[stage]);
    assert_eq!(retry_events.len(), 1);
    assert!(matches!(
        &retry_events[0],
        MonitorEvent::SessionNeedsHandoff { session_id, stage_id }
            if session_id == "session-1" && stage_id == "stage-1"
    ));
}

#[test]
fn test_merge_session_completed_event() {
    // Test that MergeSessionCompleted event can be created and compared
    let event1 = MonitorEvent::MergeSessionCompleted {
        session_id: "session-1".to_string(),
        stage_id: "stage-1".to_string(),
    };
    let event2 = MonitorEvent::MergeSessionCompleted {
        session_id: "session-1".to_string(),
        stage_id: "stage-1".to_string(),
    };
    let event3 = MonitorEvent::MergeSessionCompleted {
        session_id: "session-2".to_string(),
        stage_id: "stage-1".to_string(),
    };

    assert_eq!(event1, event2);
    assert_ne!(event1, event3);
}

#[test]
fn test_check_session_alive_without_liveness_returns_none() {
    use tempfile::TempDir;

    // Liveness is now backend-aware (LivenessService) rather than
    // peeking at the host PID file directly. A Handlers built without
    // a LivenessService deliberately returns None so the detection
    // loop skips crash reporting for that tick instead of guessing.
    let temp_dir = TempDir::new().unwrap();
    let config = MonitorConfig {
        work_dir: temp_dir.path().to_path_buf(),
        ..Default::default()
    };
    let handlers = Handlers::new(config, None);

    let mut session = Session::new();
    session.assign_to_stage("test-stage".to_string());
    session.set_pid(99999);

    let result = handlers.check_session_alive(&session).unwrap();
    assert_eq!(result, None);
}
