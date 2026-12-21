//! Tests for keeping, and otherwise retiring, the session that waits for its
//! verdict. The kill is observed through a real stand-in process, as
//! `verdict_apply_tests.rs` does.

use std::fs::{DirBuilder, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use chrono::{Duration, Utc};

use super::verdict_apply_tests::{
    handoff_work_dir, orchestrator_for, running_tmux_session, stage_needing_adjudication,
    write_dispute_request, write_verdict,
};
use crate::fs::dispute_lock::lock_stage_dispute_dir_for_daemon;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::fs::verdict_wait_lease::{VerdictWaitLease, LEASE_FILE};
use crate::host_verify::apply::{apply_finished, Applied};
use crate::host_verify::submit::cancel;
use crate::models::dispute::{
    applied_marker, dispute_dir, verdict_file, Citation, DisputeVerdict, DisputeVerdictRecord,
    CLOSED_MARKER,
};
use crate::models::session::Session;
use crate::models::stage::StageStatus;
use crate::orchestrator::core::verdict_completion::tests::{
    queue_verdict_job, write_accepted_integrity_dispute,
};
use crate::orchestrator::monitor::{write_heartbeat, Heartbeat};
use crate::orchestrator::terminal::launch::{session_scratch_dir, write_test_pid_identity};
use crate::test_stand_in::{orphan, require_orphan_signals, Orphan};

const STAGE: &str = "test-stage";

/// A saved, running stage session with a live stand-in process behind it.
fn live_stage_session(work: &Path) -> (Session, Orphan) {
    let session = running_tmux_session(work);
    let stand_in = orphan();
    write_test_pid_identity(work, &session, stand_in.pid()).unwrap();
    assert!(crate::process::is_process_alive(stand_in.pid()));
    (session, stand_in)
}

/// `test-stage` under adjudication naming a live session of its own.
fn disputing_stage(work: &Path) -> (Session, Orphan) {
    stage_needing_adjudication(work);
    let (session, stand_in) = live_stage_session(work);
    update_stage(STAGE, work, |stage| {
        stage.session = Some(session.id.clone());
        Ok(())
    })
    .unwrap();
    (session, stand_in)
}

fn scratch_dir(work: &Path, session: &Session) -> PathBuf {
    let dir = session_scratch_dir(work, &session.id).unwrap();
    DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&dir)
        .unwrap();
    dir
}

fn take_lease(work: &Path, session: &Session) -> VerdictWaitLease {
    VerdictWaitLease::acquire(&scratch_dir(work, session), STAGE, &session.id).unwrap()
}

fn write_reject(work: &Path, id: u32) {
    let record = DisputeVerdictRecord {
        id,
        stage_id: STAGE.to_string(),
        verdict: DisputeVerdict::Reject {
            citations: vec![Citation {
                file: "src/a.rs".to_string(),
                line: Some(1),
                excerpt: "let x = y;".to_string(),
                claim: "the criterion is satisfiable".to_string(),
            }],
            reasoning: "the criterion stands".to_string(),
        },
        adjudicator_attempt_count: 1,
        created_at: chrono::Utc::now(),
        model: "test".to_string(),
        session_id: None,
    };
    let yaml = crate::yaml::to_string(&record).unwrap();
    std::fs::write(
        verdict_file(&work.join("disputes"), STAGE, id),
        format!("---\n{yaml}---\n\n# Verdict {STAGE}/{id}\n"),
    )
    .unwrap();
}

fn run_verdict_pass(work: &Path, root: &Path) {
    orchestrator_for(work, root)
        .apply_pending_verdicts()
        .unwrap();
}

#[test]
fn a_reject_retires_the_kept_session() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (session, stand_in) = disputing_stage(&work);
    write_dispute_request(&work, STAGE, 1);
    write_reject(&work, 1);
    let _lease = take_lease(&work, &session);

    run_verdict_pass(&work, temp.path());

    let stage = load_stage(STAGE, &work).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsHumanReview);
    assert!(!crate::process::is_process_alive(stand_in.pid()));
    assert_eq!(stage.session, None);
}

/// A live lock in A's scratch directory whose record names session B.
fn foreign_lease(dir: &Path) -> File {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.join(LEASE_FILE))
        .unwrap();
    let record =
        format!("{{\"v\":1,\"stage_id\":\"{STAGE}\",\"session_id\":\"session-b\",\"pid\":1}}\n");
    file.write_all(record.as_bytes()).unwrap();
    // SAFETY: `file` owns a valid open descriptor for the length of the call.
    let locked = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    assert_eq!(locked, 0);
    file
}

#[test]
fn a_lease_naming_another_session_is_not_kept() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (session, stand_in) = disputing_stage(&work);
    write_dispute_request(&work, STAGE, 1);
    write_verdict(&work, STAGE, 1, None);
    let _holder = foreign_lease(&scratch_dir(&work, &session));

    run_verdict_pass(&work, temp.path());

    assert!(!crate::process::is_process_alive(stand_in.pid()));
    let stage = load_stage(STAGE, &work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.session, None);
}

#[test]
fn a_second_live_agent_disables_keeping() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (session, stand_in) = disputing_stage(&work);
    let (_second, second_stand_in) = live_stage_session(&work);
    write_dispute_request(&work, STAGE, 1);
    write_verdict(&work, STAGE, 1, None);
    let _lease = take_lease(&work, &session);

    run_verdict_pass(&work, temp.path());

    assert!(!crate::process::is_process_alive(stand_in.pid()));
    assert!(!crate::process::is_process_alive(second_stand_in.pid()));
    let stage = load_stage(STAGE, &work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.session, None);
}

/// `loom stage hold` on the stage, as the operator writes it.
fn hold(work: &Path) {
    update_stage(STAGE, work, |stage| {
        stage.held = true;
        Ok(())
    })
    .unwrap();
}

/// The held stage went back to the queue with its session retired.
fn assert_held_and_retired(work: &Path, stand_in: &Orphan) {
    let stage = load_stage(STAGE, work).unwrap();
    assert_eq!(stage.status, StageStatus::Queued);
    assert!(stage.held);
    assert_eq!(stage.session, None);
    assert!(!crate::process::is_process_alive(stand_in.pid()));
}

#[test]
fn an_operator_held_stage_is_not_resumed() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (session, stand_in) = disputing_stage(&work);
    write_dispute_request(&work, STAGE, 1);
    write_verdict(&work, STAGE, 1, None);
    hold(&work);
    let _lease = take_lease(&work, &session);

    run_verdict_pass(&work, temp.path());

    assert_held_and_retired(&work, &stand_in);
}

/// A hold written after the daemon chose to keep the session: the apply sees
/// it on the fresh stage, and settling retires the session.
#[test]
fn a_hold_written_after_the_probe_still_retires_the_kept_session() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (session, stand_in) = disputing_stage(&work);
    write_dispute_request(&work, STAGE, 1);
    write_verdict(&work, STAGE, 1, None);
    let _lease = take_lease(&work, &session);
    let mut orchestrator = orchestrator_for(&work, temp.path());
    let claim = lock_stage_dispute_dir_for_daemon(&work.join("disputes").join(STAGE)).unwrap();
    let kept = orchestrator.waiting_session_to_keep(STAGE).unwrap();
    hold(&work);

    orchestrator
        .adjudicators
        .apply_verdict_claimed(&work, STAGE, 1, &claim, Some(&kept.id))
        .unwrap();
    let resumed = orchestrator.settle_kept_session(STAGE, 1, &kept);

    assert!(resumed.is_none());
    assert_held_and_retired(&work, &stand_in);
}

/// A request a crash left unpublished and a reset closed unjudged is newer than
/// the dispute that was judged; it must not hide the survivor.
#[test]
fn the_sweep_retires_a_survivor_behind_a_closed_orphan() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (_session, stand_in) = disputing_stage(&work);
    let disputes = work.join("disputes");
    write_dispute_request(&work, STAGE, 1);
    std::fs::write(applied_marker(&disputes, STAGE, 1), "").unwrap();
    write_dispute_request(&work, STAGE, 2);
    std::fs::write(dispute_dir(&disputes, STAGE, 2).join(CLOSED_MARKER), "").unwrap();
    update_stage(STAGE, &work, |stage| {
        let receipts = &mut stage.tally.request_receipts;
        receipts.insert("dispute-published:1".to_string(), 1);
        Ok(())
    })
    .unwrap();

    run_verdict_pass(&work, temp.path());

    assert!(!crate::process::is_process_alive(stand_in.pid()));
    assert_eq!(load_stage(STAGE, &work).unwrap().session, None);
}

fn assert_session_waits(work: &Path, session: &Session, stand_in: &Orphan) {
    let stage = load_stage(STAGE, work).unwrap();
    assert_eq!(stage.status, StageStatus::NeedsAdjudication);
    assert_eq!(stage.session.as_deref(), Some(session.id.as_str()));
    assert!(crate::process::is_process_alive(stand_in.pid()));
}

fn held_completion(work: &Path, root: &Path) -> (Session, Orphan, VerdictWaitLease) {
    let (session, stand_in) = disputing_stage(work);
    write_accepted_integrity_dispute(work);
    let lease = take_lease(work, &session);
    // Keep a job deciding the stage across sweeps so a missing Complete run
    // cannot hand it back during the pass that applies the verdict.
    queue_verdict_job(work);

    run_verdict_pass(work, root);

    assert!(applied_marker(&work.join("disputes"), STAGE, 1).exists());
    assert_session_waits(work, &session, &stand_in);
    (session, stand_in, lease)
}

#[test]
fn a_held_verdict_keeps_a_session_that_holds_the_lease_across_sweeps() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (session, stand_in, _lease) = held_completion(&work, temp.path());

    run_verdict_pass(&work, temp.path());

    assert_session_waits(&work, &session, &stand_in);
}

#[test]
fn the_sweep_retires_a_kept_session_that_died() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (_session, stand_in, _lease) = held_completion(&work, temp.path());
    let pid = stand_in.pid();
    drop(stand_in);
    assert!(!crate::process::is_process_alive(pid));

    run_verdict_pass(&work, temp.path());

    assert_session_released(&work);
}

fn assert_session_released(work: &Path) {
    let stage = load_stage(STAGE, work).unwrap();
    assert!(matches!(
        stage.status,
        StageStatus::NeedsAdjudication | StageStatus::Queued
    ));
    assert_eq!(stage.session, None);
}

fn write_wait_heartbeat(work: &Path, session: &Session, age_seconds: i64) {
    let mut heartbeat = Heartbeat::new(STAGE.to_string(), session.id.clone());
    heartbeat.timestamp = Utc::now() - Duration::seconds(age_seconds);
    heartbeat.progress_at = Some(heartbeat.timestamp);
    write_heartbeat(work, &heartbeat).unwrap();
}

#[test]
fn the_sweep_keeps_a_kept_session_between_wait_calls() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (session, stand_in, lease) = held_completion(&work, temp.path());
    drop(lease);
    write_wait_heartbeat(&work, &session, 60);

    run_verdict_pass(&work, temp.path());

    assert_session_waits(&work, &session, &stand_in);
}

#[test]
fn the_sweep_retires_a_kept_session_past_the_grace() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (session, stand_in, lease) = held_completion(&work, temp.path());
    drop(lease);
    write_wait_heartbeat(&work, &session, 700);

    run_verdict_pass(&work, temp.path());

    assert_session_released(&work);
    assert!(!crate::process::is_process_alive(stand_in.pid()));
}

#[test]
fn an_operator_hold_during_the_held_completion_retires_the_session() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (_session, stand_in, _lease) = held_completion(&work, temp.path());
    hold(&work);
    let cancelled = cancel(&work, STAGE, "the job ended").unwrap().unwrap();
    let applied = apply_finished(&work, &cancelled).unwrap();
    assert!(matches!(applied, Applied::Ignored(_)), "{applied:?}");

    run_verdict_pass(&work, temp.path());

    assert_held_and_retired(&work, &stand_in);
}

/// A wait that has locked the lease and not yet written its record probes as
/// foreign; the recent heartbeat still counts.
#[test]
fn the_sweep_keeps_a_session_whose_lease_probes_foreign_between_heartbeats() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (session, stand_in, lease) = held_completion(&work, temp.path());
    drop(lease);
    let dir = scratch_dir(&work, &session);
    std::fs::remove_file(dir.join(LEASE_FILE)).unwrap();
    let _holder = foreign_lease(&dir);
    write_wait_heartbeat(&work, &session, 60);

    run_verdict_pass(&work, temp.path());

    assert_session_waits(&work, &session, &stand_in);
}

#[test]
fn the_sweep_retires_a_session_left_on_a_settled_stage() {
    require_orphan_signals!();
    let temp = handoff_work_dir();
    let work = temp.path().join(".loom/work");
    let (_session, stand_in) = disputing_stage(&work);
    write_dispute_request(&work, STAGE, 1);
    std::fs::write(applied_marker(&work.join("disputes"), STAGE, 1), "").unwrap();

    run_verdict_pass(&work, temp.path());

    assert!(
        !crate::process::is_process_alive(stand_in.pid()),
        "a session left on a stage with every dispute applied must be retired"
    );
    assert_eq!(load_stage(STAGE, &work).unwrap().session, None);
}
