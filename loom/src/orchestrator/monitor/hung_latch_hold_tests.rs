//! The hold a stage's running host job puts on its sessions' escalation.

use chrono::{Duration as ChronoDuration, Utc};
use tempfile::TempDir;

use super::super::foreground::CommandProgress;
use super::queue_hold::tests::{entry, write_queue};
use super::*;
use crate::host_verify::slot_wait::{save_slot_wait, SlotWait};
use crate::host_verify::{new_job_id, store, JobKind, JobState};
use crate::units::queue::{UnitState, Verdict};
use crate::verify::criteria::CachePolicy;

fn isolated_monitor() -> (TempDir, super::super::Monitor) {
    let temp = TempDir::new().unwrap();
    let monitor = super::super::Monitor::new(MonitorConfig {
        work_dir: temp.path().to_path_buf(),
        ..Default::default()
    });
    (temp, monitor)
}

fn sample_command(
    monitor: &mut super::super::Monitor,
    baseline: chrono::DateTime<Utc>,
    now: chrono::DateTime<Utc>,
    ticks: u64,
) -> bool {
    monitor.detection.record_command_progress(
        "session-1",
        CommandProgress {
            pid: 42,
            started: Some(7),
            cpu_ticks: ticks,
        },
        baseline,
        300,
        now,
    )
}

#[test]
fn progress_after_detection_rearms_escalation_when_the_command_stalls_again() {
    let now = Utc::now();
    let baseline = now - ChronoDuration::seconds(900);
    let (_temp, mut monitor) = isolated_monitor();
    assert!(!sample_command(&mut monitor, baseline, now, 10));
    monitor
        .detection
        .record_hung_report("session-1", 900, 300, None);
    assert!(!monitor
        .detection
        .hung_report_due("session-1", 900, 300, None));

    // The handler sees CPU growth after detection has already latched the report.
    assert!(sample_command(&mut monitor, baseline, now, 11));
    monitor.defer_hung_escalation("session-1");
    let (reported, escalated) = monitor.detection.hung_latches();
    assert!(reported.contains("session-1"));
    assert!(!escalated.contains("session-1"));
    assert!(!monitor
        .detection
        .hung_report_due("session-1", 900, 300, Some(HELD_LINE)));
    assert!(sample_command(
        &mut monitor,
        baseline,
        now + ChronoDuration::seconds(299),
        11
    ));

    // No heartbeat or further CPU growth: the measured progress expires exactly once.
    assert!(!sample_command(
        &mut monitor,
        baseline,
        now + ChronoDuration::seconds(300),
        11
    ));
    assert!(monitor
        .detection
        .hung_report_due("session-1", 1200, 300, None));
    monitor
        .detection
        .record_hung_report("session-1", 1200, 300, None);
    assert!(!monitor
        .detection
        .hung_report_due("session-1", 1500, 300, None));
}

#[test]
fn foreground_cpu_growth_holds_but_an_idle_command_expires() {
    let now = Utc::now();
    let baseline = now - ChronoDuration::seconds(300);
    let mut detection = Detection::new();
    assert!(detection.record_command_progress(
        "session-1",
        CommandProgress {
            pid: 42,
            started: Some(7),
            cpu_ticks: 10,
        },
        baseline,
        300,
        now,
    ));
    assert!(!detection.record_command_progress(
        "session-1",
        CommandProgress {
            pid: 42,
            started: Some(7),
            cpu_ticks: 10,
        },
        baseline,
        300,
        now + ChronoDuration::seconds(300),
    ));
    assert!(detection.record_command_progress(
        "session-1",
        CommandProgress {
            pid: 42,
            started: Some(7),
            cpu_ticks: 11,
        },
        baseline,
        300,
        now + ChronoDuration::seconds(300),
    ));
    detection.clear_hung_report("session-1");
    assert!(!detection.foreground_commands_seen.contains_key("session-1"));
}

/// Stage-1, owned by session-1.
fn stage() -> Stage {
    Stage {
        id: "stage-1".to_string(),
        session: Some("session-1".to_string()),
        ..Stage::default()
    }
}

#[test]
fn silence_is_held_while_a_native_worker_is_active() {
    let temp = TempDir::new().unwrap();
    let mut session = Session::new();
    session.stage_id = Some("stage-1".into());
    let watcher = HeartbeatWatcher::new();
    let mut detection = Detection::new();
    assert_ne!(
        detection.silence_completion_line(&session, Some(&stage()), &watcher, 300, temp.path()),
        Some(HELD_LINE)
    );
    crate::host_verify::submit::native_hold_tests::seed(temp.path(), "stage-1");
    assert_eq!(
        detection.silence_completion_line(&session, Some(&stage()), &watcher, 300, temp.path()),
        Some(HELD_LINE)
    );
}

#[test]
fn a_moving_queue_keeps_the_line_out_of_reach() {
    let temp = TempDir::new().unwrap();
    let mut session = Session::new();
    session.id = "session-1".into();
    session.stage_id = Some("stage-1".into());
    let watcher = HeartbeatWatcher::new();
    let mut detection = Detection::new();
    // The first warning is out; only the escalating report is in question.
    detection.record_hung_report("session-1", 310, 300, Some(HELD_LINE));
    let mut escalates = |verdict| {
        let unit = entry("w1", UnitState::Ended, Some(verdict));
        write_queue(temp.path(), "stage-1", vec![unit]);
        let line =
            detection.silence_completion_line(&session, Some(&stage()), &watcher, 300, temp.path());
        detection.hung_report_due("session-1", 900, 300, line)
    };

    assert!(!escalates(Verdict::Checking));
    assert!(escalates(Verdict::Passed));
}

/// Save stage-1's current job in `state`, started `started_secs_ago`.
fn save_job(work_dir: &Path, state: JobState, started_secs_ago: i64) -> JobRecord {
    let started = Utc::now() - ChronoDuration::seconds(started_secs_ago);
    let record = JobRecord {
        id: new_job_id(),
        submission_order: 0,
        stage_id: "stage-1".to_string(),
        session_id: "session-1".to_string(),
        kind: JobKind::Complete,
        head: "a".repeat(40),
        tree_digest: "b".repeat(64),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        state,
        requests: Vec::new(),
        queued_at: started,
        started_at: Some(started),
        finished_at: None,
        pid: None,
        detail: None,
        at_base: false,
    };
    store::save_current(work_dir, &record).unwrap();
    record
}

#[test]
fn a_running_job_within_its_deadline_holds_the_escalation() {
    let temp = TempDir::new().unwrap();
    save_job(temp.path(), JobState::Running, 60);

    assert!(host_job_holds_escalation(temp.path(), &stage(), Utc::now()));

    let mut detection = Detection::new();
    detection.record_hung_report("session-1", 310, 300, Some(HELD_LINE));
    assert!(!detection.hung_report_due("session-1", 5_000, 300, Some(HELD_LINE)));
    detection.record_hung_report("session-1", 5_000, 300, Some(HELD_LINE));
    let (reported, escalated) = detection.hung_latches();
    assert!(
        reported.contains("session-1"),
        "the warning is still reported"
    );
    assert!(
        !escalated.contains("session-1"),
        "the escalation is not spent"
    );
}

#[test]
fn a_finished_or_overdue_job_releases_the_escalation() {
    let temp = TempDir::new().unwrap();
    assert!(!host_job_holds_escalation(
        temp.path(),
        &stage(),
        Utc::now()
    ));

    save_job(temp.path(), JobState::Passed, 60);
    assert!(!host_job_holds_escalation(
        temp.path(),
        &stage(),
        Utc::now()
    ));

    let past_deadline = i64::try_from(job_deadline_secs(&stage())).unwrap() + 1;
    save_job(temp.path(), JobState::Running, past_deadline);
    assert!(!host_job_holds_escalation(
        temp.path(),
        &stage(),
        Utc::now()
    ));

    let mut detection = Detection::new();
    detection.record_hung_report("session-1", 310, 300, Some(HELD_LINE));
    assert!(
        detection.hung_report_due("session-1", 900, 300, None),
        "once released, the held escalation is reported"
    );
}

#[test]
fn a_job_relayed_by_another_session_holds_nothing() {
    let temp = TempDir::new().unwrap();
    save_job(temp.path(), JobState::Running, 60);
    let now = Utc::now();
    let successor = Stage {
        session: Some("session-2".to_string()),
        ..stage()
    };

    assert!(host_job_holds_session(
        temp.path(),
        &stage(),
        "session-1",
        now
    ));
    assert!(
        !host_job_holds_session(temp.path(), &successor, "session-2", now),
        "a crashed session's job held its successor's escalation"
    );
    assert!(!host_job_holds_escalation(temp.path(), &successor, now));
    let unowned = Stage {
        session: None,
        ..stage()
    };
    assert!(!host_job_holds_escalation(temp.path(), &unowned, now));
}

#[test]
fn a_job_waiting_for_a_check_slot_holds_past_its_deadline() {
    let temp = TempDir::new().unwrap();
    let deadline = i64::try_from(job_deadline_secs(&stage())).unwrap();
    let record = save_job(temp.path(), JobState::Running, deadline + 30);
    let now = Utc::now();
    assert!(!host_job_holds_escalation(temp.path(), &stage(), now));

    let waiting = SlotWait {
        waited_ms: 20_000,
        waiting_since: Some(now - ChronoDuration::seconds(20)),
    };
    save_slot_wait(
        temp.path(),
        record.kind,
        &record.stage_id,
        &record.id,
        &waiting,
    )
    .unwrap();
    assert!(host_job_holds_escalation(temp.path(), &stage(), now));

    let finished_wait = SlotWait {
        waited_ms: 60_000,
        waiting_since: None,
    };
    save_slot_wait(
        temp.path(),
        record.kind,
        &record.stage_id,
        &record.id,
        &finished_wait,
    )
    .unwrap();
    assert!(host_job_holds_escalation(temp.path(), &stage(), now));
    assert!(!host_job_holds_escalation(
        temp.path(),
        &stage(),
        now + ChronoDuration::seconds(40),
    ));
}
