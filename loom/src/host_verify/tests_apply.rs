//! Tests for `apply::apply_finished` on a `Complete` job: what a finished run
//! does to the stage, the session and the session's completion checkpoint.
//! The recovery and durability cases are in `tests_apply_recovery`.

use super::apply::{Applied, APPLIED_MARKER};
use super::tests_complete_support::{ignored, Fixture, SESSION, STAGE};
use super::{store, CriterionOutcome, JobKind, JobRecord, JobResult, JobState};
use crate::handoff::CompletionPhase;
use crate::models::session::SessionStatus;
use crate::models::stage::{RetryBounds, StageStatus, StageType};

fn fixture() -> Fixture {
    Fixture::new(StageType::Standard, 1)
}

#[test]
#[serial_test::serial]
fn a_passing_job_completes_the_stage_and_records_the_receipt() {
    let fx = fixture();
    let record = fx.passed();
    let applied = fx.apply(&record).expect("apply");
    match applied {
        Applied::Completed { commit } => assert_eq!(commit, record.head),
        other => panic!("expected Completed, got {other:?}"),
    }
    let stage = fx.load_stage();
    assert_eq!(stage.status, StageStatus::Completed);
    assert_eq!(
        stage.completed_commit.as_deref(),
        Some(record.head.as_str())
    );
    assert!(
        fx.receipt_names(&record),
        "the receipt names the job and its head"
    );
    let checkpoint = fx.checkpoint().expect("a checkpoint");
    let observed = checkpoint
        .observations
        .iter()
        .find(|observation| observation.evidence_nonce == record.id)
        .expect("the job is an observed attempt");
    assert_eq!(observed.phase, CompletionPhase::VerifiedPendingAck);
    let latest = fx.latest();
    assert_eq!(latest.evidence_nonce, record.id);
    assert_eq!(latest.commit, record.head);
    assert_eq!(latest.exact_command, "loom stage complete stage-a");
    let criteria: Vec<_> = latest
        .verification
        .criteria
        .iter()
        .map(|c| (c.id.as_str(), c.passed))
        .collect();
    assert_eq!(criteria, [("acceptance-0", true)]);
    assert_eq!(fx.session_status(), SessionStatus::Completed);
    assert!(
        !fx.signal_exists(),
        "the retired session's signal is removed"
    );
    assert!(fx.marked(&record), "the applied marker is written last");
}

#[test]
#[serial_test::serial]
fn a_failing_job_writes_tool_failed_with_every_label() {
    let fx = fixture();
    let outcomes = [
        ("acceptance-0", true),
        ("acceptance-1", false),
        ("contracts", false),
    ];
    let record = fx.finished(JobKind::Complete, JobState::Failed, &outcomes);
    let applied = fx.apply(&record).expect("apply");
    assert!(matches!(applied, Applied::Recorded), "{applied:?}");
    let latest = fx.latest();
    assert_eq!(latest.phase, CompletionPhase::ToolFailed);
    assert_eq!(latest.evidence_nonce, record.id);
    assert_eq!(latest.commit, record.head);
    assert_eq!(latest.exact_command, "loom stage complete stage-a");
    let criteria: Vec<_> = latest
        .verification
        .criteria
        .iter()
        .map(|c| (c.id.as_str(), c.passed))
        .collect();
    assert_eq!(criteria, outcomes);
    let diagnostic = latest.diagnostic_first_line.expect("a diagnostic");
    assert!(diagnostic.contains("acceptance-1"), "{diagnostic}");
    let stage = fx.load_stage();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.completed_commit, None);
    assert_eq!(fx.session_status(), SessionStatus::Running);
}

#[test]
#[serial_test::serial]
fn a_cancelled_or_interrupted_job_writes_no_checkpoint() {
    let fx = fixture();
    for state in [JobState::Cancelled, JobState::Interrupted] {
        let record = fx.finished(JobKind::Complete, state, &[]);
        let applied = fx.apply(&record).expect("apply");
        assert!(
            matches!(applied, Applied::Recorded),
            "{state:?}: {applied:?}"
        );
        assert!(fx.checkpoint().is_none(), "{state:?} wrote a checkpoint");
        assert_eq!(fx.load_stage().status, StageStatus::Executing);
        assert_eq!(fx.session_status(), SessionStatus::Running);
    }
}

#[test]
#[serial_test::serial]
fn a_head_that_moved_after_the_run_is_rejected() {
    let fx = fixture();
    let record = fx.passed();
    fx.commit_empty();
    let applied = fx.apply(&record).expect("apply");
    assert!(matches!(applied, Applied::Recorded), "{applied:?}");
    fx.assert_rejected(&record);
    assert_eq!(
        fx.session_status(),
        SessionStatus::Running,
        "the session keeps working"
    );
}

#[test]
#[serial_test::serial]
fn a_policy_amended_after_the_run_is_rejected() {
    let fx = fixture();
    let record = fx.passed();
    fx.amend_policy();
    let applied = fx.apply(&record).expect("apply");
    assert!(matches!(applied, Applied::Recorded), "{applied:?}");
    fx.assert_rejected(&record);
}

#[test]
#[serial_test::serial]
fn a_passing_job_of_a_session_that_lost_the_stage_is_rejected() {
    let fx = fixture();
    let record = fx.passed();
    fx.hand_stage_to_successor();
    let applied = fx.apply(&record).expect("apply");
    assert!(matches!(applied, Applied::Recorded), "{applied:?}");
    let latest = fx.latest();
    assert_eq!(latest.phase, CompletionPhase::DaemonRejected);
    assert_eq!(latest.session_id, SESSION);
    assert_eq!(latest.evidence_nonce, record.id);
    let stage = fx.load_stage();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.session.as_deref(), Some("session-b"));
    assert_eq!(stage.completed_commit, None);
}

#[test]
#[serial_test::serial]
fn a_failing_job_of_a_session_that_lost_the_stage_is_ignored() {
    let fx = fixture();
    let record = fx.finished(
        JobKind::Complete,
        JobState::Failed,
        &[("acceptance-0", false)],
    );
    fx.hand_stage_to_successor();
    let reason = ignored(fx.apply(&record).expect("apply"));
    assert_eq!(reason, "session no longer owns the stage");
    assert!(
        fx.checkpoint().is_none(),
        "the successor runs its own completion"
    );
    assert_eq!(fx.load_stage().status, StageStatus::Executing);
}

// Failed-run accounting. The failure texts come from several ecosystems'
// runners, so the fingerprint cannot depend on cargo output.

fn libtest_failure(seconds: &str) -> String {
    format!(
        "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; \
         finished in {seconds}"
    )
}

fn pytest_failure(seconds: &str) -> String {
    format!("FAILED tests/test_app.py::test_total - assert 1 == 2 (1 failed in {seconds})")
}

/// A finished, failed job whose one criterion printed `summary`.
fn failed_with(fx: &Fixture, kind: JobKind, summary: &str) -> JobRecord {
    let record = fx.record(kind, JobState::Failed);
    let result = JobResult {
        job_id: record.id.clone(),
        head: record.head.clone(),
        passed: false,
        criteria: vec![CriterionOutcome {
            label: "acceptance-0".to_string(),
            passed: false,
            summary: summary.to_string(),
            log: None,
            duration_ms: None,
            origin: None,
        }],
        error: None,
        policy_hash: Some(fx.policy()),
    };
    store::save_result(&fx.work_dir, STAGE, &result).expect("save result");
    record
}

/// Apply a new failed job printing `summary`; the stage's retry state after it.
fn run_failed(fx: &Fixture, kind: JobKind, summary: &str) -> RetryBounds {
    let record = failed_with(fx, kind, summary);
    fx.apply(&record).expect("apply");
    fx.load_stage().retry
}

fn forget_applied(fx: &Fixture, record: &JobRecord) {
    let dir = store::job_dir(&fx.work_dir, STAGE, &record.id).expect("job dir");
    std::fs::remove_file(dir.join(APPLIED_MARKER)).expect("remove the applied marker");
}

#[test]
#[serial_test::serial]
fn every_failed_completion_is_charged_whatever_its_text() {
    let fx = fixture();
    for case in 0..8 {
        let text = format!("--- FAIL: TestCase{case} (0.00s)");
        let retry = run_failed(&fx, JobKind::Complete, &text);
        assert_eq!(retry.failed_runs, case + 1);
    }
    assert!(fx.load_stage().retry.failed_runs_exhausted());
}

#[test]
#[serial_test::serial]
fn identical_completion_failures_are_charged_each_time() {
    let fx = fixture();
    for case in 0..8 {
        let text = libtest_failure(&format!("0.{case}2s"));
        run_failed(&fx, JobKind::Complete, &text);
    }
    assert_eq!(fx.load_stage().retry.failed_runs, 8);
}

#[test]
#[serial_test::serial]
fn a_check_is_charged_only_when_it_repeats_the_previous_failure() {
    let fx = fixture();
    let first = run_failed(&fx, JobKind::Check, &pytest_failure("0.12s"));
    assert_eq!(first.failed_runs, 0);
    let stored = first
        .failed_runs_fingerprint
        .expect("the fingerprint is kept");

    let second = run_failed(&fx, JobKind::Check, &pytest_failure("3.40s"));

    assert_eq!(second.failed_runs, 1);
    assert_eq!(second.failed_runs_fingerprint, Some(stored));
}

#[test]
#[serial_test::serial]
fn checks_whose_failures_change_are_never_charged() {
    let fx = fixture();
    for case in 0..10 {
        let text = format!("FAILED tests/test_app.py::test_{case} - assert False");
        let retry = run_failed(&fx, JobKind::Check, &text);
        assert_eq!(retry.failed_runs, 0, "check {case}");
    }
}

#[test]
#[serial_test::serial]
fn a_counted_job_applied_twice_is_charged_once() {
    let fx = fixture();
    let record = failed_with(&fx, JobKind::Complete, &libtest_failure("0.52s"));
    fx.apply(&record).expect("apply");
    assert_eq!(fx.load_stage().retry.failed_runs, 1);

    forget_applied(&fx, &record);
    fx.apply(&record).expect("apply again");

    assert_eq!(fx.load_stage().retry.failed_runs, 1);
}

#[test]
#[serial_test::serial]
fn an_uncounted_job_applied_twice_stays_uncharged() {
    let fx = fixture();
    let record = failed_with(&fx, JobKind::Check, &libtest_failure("0.52s"));
    fx.apply(&record).expect("apply");

    forget_applied(&fx, &record);
    fx.apply(&record).expect("apply again");

    let retry = fx.load_stage().retry;
    assert_eq!(retry.failed_runs, 0);
    assert_eq!(retry.failed_runs_job.as_deref(), Some(record.id.as_str()));
}

#[test]
#[serial_test::serial]
fn a_replayed_uncounted_check_is_not_reported_as_counted() {
    let fx = fixture();
    run_failed(&fx, JobKind::Complete, &libtest_failure("0.52s"));
    let record = failed_with(&fx, JobKind::Check, &pytest_failure("0.12s"));
    fx.apply(&record).expect("apply");

    forget_applied(&fx, &record);
    let reason = ignored(fx.apply(&record).expect("apply again"));

    assert_eq!(
        reason,
        "failed check already recorded: 1 of 8 failed runs counted, this replay adds none"
    );
    assert_eq!(fx.load_stage().retry.failed_runs, 1);
}

#[test]
#[serial_test::serial]
fn a_check_at_base_or_of_the_contracts_charges_nothing() {
    let fx = fixture();
    let before = run_failed(&fx, JobKind::Check, &pytest_failure("0.12s"));
    for flag in ["at_base", "contracts"] {
        let mut record = failed_with(&fx, JobKind::Check, &pytest_failure("0.12s"));
        record.at_base = flag == "at_base";
        record.contracts = flag == "contracts";
        fx.apply(&record).expect("apply");
        assert_eq!(fx.load_stage().retry, before, "{flag}");
    }
}

#[test]
#[serial_test::serial]
fn a_check_of_a_session_that_lost_the_stage_charges_nothing() {
    let fx = fixture();
    let record = failed_with(&fx, JobKind::Check, &pytest_failure("0.12s"));
    fx.hand_stage_to_successor();

    let reason = ignored(fx.apply(&record).expect("apply"));

    assert_eq!(reason, "session no longer owns the stage");
    assert_eq!(fx.load_stage().retry, RetryBounds::default());
}

#[test]
#[serial_test::serial]
fn a_cancelled_completion_charges_nothing() {
    let fx = fixture();
    let outcomes = [("acceptance-0", false)];
    let record = fx.finished(JobKind::Complete, JobState::Cancelled, &outcomes);
    fx.apply(&record).expect("apply");
    assert_eq!(fx.load_stage().retry, RetryBounds::default());
}

#[test]
#[serial_test::serial]
fn a_check_loop_after_a_different_completion_failure_is_still_bounded() {
    let fx = fixture();
    let completion = run_failed(&fx, JobKind::Complete, &libtest_failure("0.52s"));
    assert_eq!(completion.failed_runs, 1);

    let first = run_failed(&fx, JobKind::Check, &pytest_failure("0.12s"));
    assert_eq!(first.failed_runs, 1, "a new failure is progress");
    let second = run_failed(&fx, JobKind::Check, &pytest_failure("0.31s"));
    assert_eq!(second.failed_runs, 2);
}
