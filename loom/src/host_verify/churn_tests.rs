//! Replay, ownership and clearing rules of the failed-run charges.

use std::fs;

use super::super::super::apply::APPLIED_MARKER;
use super::super::super::tests_complete_support::{Fixture, STAGE};
use super::super::super::{new_job_id, store, JobKind, JobRecord, JobState};
use super::{charge_failed_run, UNJOINED_AUTORUN};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{RunKind, StageStatus, StageType};

/// A failed completion job reserved as the stage's `order`th submission.
fn failed_run(fx: &Fixture, order: u64, label: &str) -> JobRecord {
    let mut record = fx.finished(JobKind::Complete, JobState::Failed, &[(label, false)]);
    record.submission_order = order;
    record
}

fn forget_marker(fx: &Fixture, record: &JobRecord) {
    let dir = store::job_dir(&fx.work_dir, STAGE, &record.id).unwrap();
    fs::remove_file(dir.join(APPLIED_MARKER)).unwrap();
}

#[test]
#[serial_test::serial]
fn a_job_retried_after_a_newer_one_is_not_charged_again() {
    let fx = Fixture::new(StageType::Standard, 1);
    let older = failed_run(&fx, 1, "acceptance-0");
    let newer = failed_run(&fx, 2, "acceptance-1");
    fx.apply(&older).unwrap();
    forget_marker(&fx, &older);
    fx.apply(&newer).unwrap();
    let after_newer = fx.load_stage().retry;

    fx.apply(&older).unwrap();

    assert_eq!(fx.load_stage().retry, after_newer);
    assert_eq!(after_newer.failed_runs, 2);
}

#[test]
#[serial_test::serial]
fn an_older_job_applied_after_a_newer_one_keeps_the_newer_fingerprint() {
    let fx = Fixture::new(StageType::Standard, 1);
    let older = failed_run(&fx, 1, "acceptance-0");
    let newer = failed_run(&fx, 2, "acceptance-1");
    fx.apply(&newer).unwrap();
    let after_newer = fx.load_stage().retry;

    fx.apply(&older).unwrap();

    let after_older = fx.load_stage().retry;
    assert_eq!(after_older.failed_runs, 2);
    assert_eq!(
        (
            after_older.failed_runs_fingerprint,
            after_older.failed_runs_job
        ),
        (
            after_newer.failed_runs_fingerprint,
            after_newer.failed_runs_job
        )
    );
}

#[test]
#[serial_test::serial]
fn a_completion_failure_charges_neither_a_parked_stage_nor_a_lost_one() {
    let fx = Fixture::new(StageType::Standard, 1);
    let record = failed_run(&fx, 1, "acceptance-0");
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.status = StageStatus::NeedsHumanReview;
        Ok(())
    })
    .unwrap();
    charge_failed_run(&fx.work_dir, &record, &[], None).unwrap();
    assert_eq!(fx.load_stage().retry.failed_runs, 0);

    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.status = StageStatus::Executing;
        Ok(())
    })
    .unwrap();
    fx.hand_stage_to_successor();
    charge_failed_run(&fx.work_dir, &record, &[], None).unwrap();
    assert_eq!(fx.load_stage().retry.failed_runs, 0);
}

fn set_status(fx: &Fixture, status: StageStatus) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.status = status.clone();
        Ok(())
    })
    .unwrap();
}

/// The statuses a session that still owns its stage can reach while its
/// completion run goes: it asked the user, or filed a dispute.
const WAITING: [StageStatus; 2] = [StageStatus::WaitingForInput, StageStatus::NeedsAdjudication];

#[test]
#[serial_test::serial]
fn a_completion_failure_applied_while_the_owner_waits_is_charged_once() {
    for status in WAITING {
        let fx = Fixture::new(StageType::Standard, 1);
        let record = failed_run(&fx, 1, "acceptance-0");
        set_status(&fx, status.clone());

        fx.apply(&record).unwrap();
        forget_marker(&fx, &record);
        fx.apply(&record).unwrap();

        assert_eq!(fx.load_stage().retry.failed_runs, 1, "{status}");
    }
}

#[test]
#[serial_test::serial]
fn a_refused_passing_run_of_a_waiting_owner_clears_the_count() {
    for status in WAITING {
        let wait = |fx: &Fixture| set_status(fx, status.clone());
        assert_eq!(counter_after_refusing(wait), 0, "{status}");
    }
}

/// Refuse a passing run of a stage already charged once, after `change`.
fn counter_after_refusing(change: impl FnOnce(&Fixture)) -> u32 {
    let fx = Fixture::new(StageType::Standard, 1);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage
            .retry
            .record_failed_run("earlier", 0, RunKind::Completion, "failure");
        Ok(())
    })
    .unwrap();
    let record = fx.passed();
    change(&fx);
    fx.apply(&record).unwrap();
    fx.load_stage().retry.failed_runs
}

#[test]
#[serial_test::serial]
fn a_refused_run_of_a_session_that_lost_the_stage_clears_nothing() {
    assert_eq!(counter_after_refusing(Fixture::hand_stage_to_successor), 1);
}

#[test]
#[serial_test::serial]
fn a_refused_run_of_a_parked_stage_clears_nothing() {
    let park = |fx: &Fixture| {
        update_stage(STAGE, &fx.work_dir, |stage| {
            stage.status = StageStatus::NeedsHumanReview;
            Ok(())
        })
        .unwrap();
    };
    assert_eq!(counter_after_refusing(park), 1);
}

fn failed_check(fx: &Fixture, order: u64, requests: &[&str]) -> JobRecord {
    let mut record = fx.finished(JobKind::Check, JobState::Failed, &[("acceptance-0", false)]);
    record.submission_order = order;
    record.requests = requests.iter().map(|id| id.to_string()).collect();
    record
}

fn answer_of(fx: &Fixture, source: &JobRecord, request_id: &str) -> JobRecord {
    let mut answer = source.clone();
    answer.id = new_job_id();
    answer.requests = vec![request_id.to_string()];
    let mut result = store::load_result(&fx.work_dir, STAGE, &source.id)
        .unwrap()
        .unwrap();
    result.job_id = answer.id.clone();
    store::save_result(&fx.work_dir, STAGE, &result).unwrap();
    answer
}

#[test]
#[serial_test::serial]
fn an_unjoined_daemon_check_that_fails_is_not_charged() {
    let fx = Fixture::new(StageType::Standard, 1);
    let record = failed_check(&fx, 1, &["autorun-1"]);

    fx.apply(&record).unwrap();

    let marker = store::load_job_file(&fx.work_dir, STAGE, &record.id, APPLIED_MARKER)
        .unwrap()
        .expect("applied marker written");
    assert_eq!(String::from_utf8(marker).unwrap(), UNJOINED_AUTORUN);
    let retry = fx.load_stage().retry;
    assert_eq!(retry.failed_runs_job, None);
    assert!(!retry.applied_orders.contains(&record.submission_order));
}

#[test]
#[serial_test::serial]
fn a_daemon_check_a_session_joined_is_charged() {
    let fx = Fixture::new(StageType::Standard, 1);
    let record = failed_check(&fx, 1, &["autorun-1", "r1"]);

    fx.apply(&record).unwrap();

    let retry = fx.load_stage().retry;
    assert_eq!(retry.failed_runs_job.as_deref(), Some(record.id.as_str()));
    assert!(retry.applied_orders.contains(&record.submission_order));
}

#[test]
#[serial_test::serial]
fn the_first_answer_to_an_unjoined_daemon_failure_is_charged_once() {
    let fx = Fixture::new(StageType::Standard, 1);
    let source = failed_check(&fx, 1, &["autorun-1"]);
    fx.apply(&source).unwrap();

    let first = answer_of(&fx, &source, "r2");
    fx.apply(&first).unwrap();
    let after_first = fx.load_stage().retry;
    assert_eq!(
        after_first.failed_runs_job.as_deref(),
        Some(first.id.as_str())
    );
    assert!(after_first.applied_orders.contains(&1));

    let second = answer_of(&fx, &source, "r3");
    fx.apply(&second).unwrap();
    assert_eq!(fx.load_stage().retry, after_first);
}
