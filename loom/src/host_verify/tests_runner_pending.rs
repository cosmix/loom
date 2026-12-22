//! Waiting checks are promoted after the running check ends and survive daemon restarts.
use super::runner::{fail_queued, HostJobRunner};
use super::runner_records::fail_unheld_running;
use super::submit::submit;
use super::tests_runner::{running, shell, state_root, tick_until, PASS, STAGE};
use super::tests_submit::{queued, subset, waiting};
use super::{signals, store, JobState};
use chrono::Utc;

#[test]
fn a_waiting_check_runs_after_the_running_check_ends() {
    let (_tmp, work) = state_root();
    let first = queued(submit(&work, &subset("r1", &[1]), Utc::now()).unwrap());
    let script = format!(r#"while [ ! -e "$LOOM_WORK_DIR/release" ]; do sleep 0.05; done; {PASS}"#);
    let mut runner = HostJobRunner::new(work.clone(), shell(&script));
    tick_until(&mut runner, &work, STAGE, running);
    let (next, _) = waiting(submit(&work, &subset("r2", &[2]), Utc::now()).unwrap());
    std::fs::write(work.join("release"), "").unwrap();
    let ended = tick_until(&mut runner, &work, STAGE, |r| {
        r.id == next.id && r.state == JobState::Passed
    });
    assert_eq!(ended.criteria, Some(vec![2]));
    assert_eq!(
        store::load_job_record(&work, STAGE, &first.id)
            .unwrap()
            .unwrap()
            .state,
        JobState::Passed
    );
    assert_eq!(store::load_pending(&work, STAGE).unwrap(), None);
}

#[test]
fn a_waiting_check_becomes_current_when_the_running_check_ends() {
    let (_tmp, work) = state_root();
    queued(submit(&work, &subset("r1", &[1]), Utc::now()).unwrap());
    let script =
        format!(r#"while [ ! -e "$LOOM_WORK_DIR/release-$1" ]; do sleep 0.05; done; {PASS}"#);
    let mut runner = HostJobRunner::new(work.clone(), shell(&script));
    tick_until(&mut runner, &work, STAGE, running);
    let (next, _) = waiting(submit(&work, &subset("r2", &[2]), Utc::now()).unwrap());
    std::fs::write(work.join("release-stage-a"), "").unwrap();
    let current = tick_until(&mut runner, &work, STAGE, |r| {
        r.id == next.id && matches!(r.state, JobState::Queued | JobState::Running)
    });
    assert_eq!(store::load_pending(&work, STAGE).unwrap(), None);
    // Exercise promotion when the current record had ended before this tick.
    store::save_pending(&work, &next).unwrap();
    let mut ended = current;
    ended.id = "99999999999999999999999999999999".into();
    ended.state = JobState::Passed;
    store::save_current(&work, &ended).unwrap();
    runner.tick().unwrap();
    assert_eq!(
        store::load_current(&work, STAGE).unwrap().unwrap().id,
        next.id
    );
    assert_eq!(store::load_pending(&work, STAGE).unwrap(), None);
}

#[test]
fn a_waiting_check_survives_a_restart() {
    let (_tmp, work) = state_root();
    let mut first = queued(submit(&work, &subset("r1", &[1]), Utc::now()).unwrap());
    first.state = JobState::Running;
    first.started_at = Some(Utc::now());
    store::save_current(&work, &first).unwrap();
    let (next, _) = waiting(submit(&work, &subset("r2", &[2]), Utc::now()).unwrap());
    signals::recover_after_restart(&work).unwrap();
    assert_eq!(
        store::load_current(&work, STAGE).unwrap().unwrap().state,
        JobState::Interrupted
    );
    let mut runner = HostJobRunner::new(work.clone(), shell(PASS));
    tick_until(&mut runner, &work, STAGE, |r| {
        r.id == next.id && r.state == JobState::Passed
    });
    assert_eq!(store::load_pending(&work, STAGE).unwrap(), None);
}

#[test]
fn a_running_job_without_a_child_is_failed_and_the_waiting_check_runs() {
    let (_tmp, work) = state_root();
    let now = Utc::now();
    let mut first = queued(submit(&work, &subset("r1", &[1]), now).unwrap());
    first.state = JobState::Running;
    first.started_at = Some(now);
    first.pid = None;
    store::save_current(&work, &first).unwrap();
    let (next, _) = waiting(submit(&work, &subset("r2", &[2]), now).unwrap());
    let mut runner = HostJobRunner::new(work.clone(), shell(PASS));
    let ended = runner.tick().unwrap();
    let failed = ended
        .iter()
        .find(|record| record.id == first.id)
        .unwrap_or_else(|| panic!("the tick did not fail the stranded job: {ended:?}"));
    assert_eq!(failed.state, JobState::Failed);
    assert_eq!(failed.detail.as_deref(), Some("verify-host never started"));
    tick_until(&mut runner, &work, STAGE, |r| {
        r.id == next.id && r.state == JobState::Passed
    });
}

#[test]
fn a_running_job_this_runner_holds_is_never_failed_by_the_scan() {
    let (_tmp, work) = state_root();
    let now = Utc::now();
    let mut first = queued(submit(&work, &subset("r1", &[1]), now).unwrap());
    first.state = JobState::Running;
    first.started_at = Some(now);
    first.pid = None;
    store::save_current(&work, &first).unwrap();
    let held = fail_unheld_running(&work, &|_| true).unwrap();
    assert!(held.is_empty());
    let kept = store::load_current(&work, STAGE).unwrap().unwrap();
    assert_eq!(kept.state, JobState::Running);
    assert_eq!(kept.detail, first.detail);
    let failed = fail_unheld_running(&work, &|_| false).unwrap();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].id, first.id);
    assert_eq!(failed[0].state, JobState::Failed);
    assert_eq!(
        failed[0].detail.as_deref(),
        Some("verify-host never started")
    );
    assert_eq!(
        store::load_current(&work, STAGE).unwrap().unwrap().state,
        JobState::Failed
    );
}

#[test]
fn with_no_runner_a_waiting_check_fails_with_the_reason() {
    let (_tmp, work) = state_root();
    let mut first = queued(submit(&work, &subset("r1", &[1]), Utc::now()).unwrap());
    let (next, _) = waiting(submit(&work, &subset("r2", &[2]), Utc::now()).unwrap());
    first.state = JobState::Passed;
    store::save_current(&work, &first).unwrap();
    let failed = fail_queued(&work, "no verify-host runner: x").unwrap();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].id, next.id);
    assert_eq!(failed[0].state, JobState::Failed);
    assert_eq!(
        failed[0].detail.as_deref(),
        Some("no verify-host runner: x")
    );
    assert_eq!(store::load_pending(&work, STAGE).unwrap(), None);
}
