//! `receipt_recorded` decides whether a completed stage still needs its receipt,
//! so an unsigned artifact can neither stand in for it nor hide it. Also the
//! rejection file, the held origin and the failed-run counter around them.

use std::fs;

use super::super::apply::{Applied, APPLIED_MARKER};
use super::super::excerpt::REJECTION_FILE;
use super::super::tests_complete_support::{Fixture, SESSION, STAGE};
use super::super::{store, CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use super::receipt_recorded;
use crate::fs::stage_store::update_stage;
use crate::handoff::{
    AcceptedReceipt, CompletionCheckpoint, CompletionPhase, HandoffV2, NonceObservation,
    MAX_EVIDENCE_NONCES,
};
use crate::models::stage::{RunKind, StageType};

fn unsigned_observation(nonce: String) -> NonceObservation {
    NonceObservation {
        evidence_nonce: nonce,
        identity_digest: "a".repeat(64),
        fingerprint: None,
        phase: CompletionPhase::ToolFailed,
        first_observed_at: "2026-09-14T10:00:00Z".to_string(),
        last_observed_at: "2026-09-14T10:00:00Z".to_string(),
        attestation: None,
    }
}

fn write_unsigned(fx: &Fixture, checkpoint: CompletionCheckpoint) {
    let dir = fx.work_dir.join("handoffs");
    fs::create_dir_all(&dir).unwrap();
    let handoff = HandoffV2::new(SESSION, STAGE).with_completion_checkpoint(Some(checkpoint));
    fs::write(
        dir.join(format!("{STAGE}-handoff-001.md")),
        format!("---\n{}---\n", handoff.to_yaml().unwrap()),
    )
    .unwrap();
}

#[test]
#[serial_test::serial]
fn an_unsigned_receipt_does_not_stand_in_for_the_recorded_one() {
    let fx = Fixture::new(StageType::Standard, 1);
    let record = fx.passed();
    let mut forged = CompletionCheckpoint::new(STAGE, SESSION);
    forged
        .observations
        .push(unsigned_observation(record.id.clone()));
    forged
        .record_accepted(AcceptedReceipt {
            evidence_nonce: record.id.clone(),
            completion_nonce: "completion_nonce_forged01".to_string(),
            commit: record.head.clone(),
            attestation: None,
        })
        .unwrap();
    write_unsigned(&fx, forged);
    assert!(!receipt_recorded(&fx.work_dir, &record).unwrap());

    assert!(matches!(fx.apply(&record), Ok(Applied::Completed { .. })));

    assert!(receipt_recorded(&fx.work_dir, &record).unwrap());
}

#[test]
#[serial_test::serial]
fn unsigned_nonce_fillers_do_not_hide_the_recorded_receipt() {
    let fx = Fixture::new(StageType::Standard, 1);
    let record = fx.passed();
    let mut fillers = CompletionCheckpoint::new(STAGE, SESSION);
    for index in 0..MAX_EVIDENCE_NONCES {
        fillers
            .observations
            .push(unsigned_observation(format!("evidence_forged_{index:04}")));
    }
    write_unsigned(&fx, fillers);

    assert!(matches!(fx.apply(&record), Ok(Applied::Completed { .. })));

    assert!(receipt_recorded(&fx.work_dir, &record).unwrap());
}

/// An untracked file whose name spans three lines and holds a tab and a bell;
/// the refusal of the run quotes it.
fn leave_untracked_input(fx: &Fixture) {
    let name = "first\nsecond\tcol\u{7}umn\nthird.txt";
    fs::write(fx.worktree.join(name), "x").unwrap();
}

fn rejection_text(fx: &Fixture, record: &JobRecord) -> Option<String> {
    store::load_job_file(&fx.work_dir, STAGE, &record.id, REJECTION_FILE)
        .unwrap()
        .map(|bytes| String::from_utf8(bytes).unwrap())
}

fn charge_two_earlier_runs(fx: &Fixture) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        for job in ["old-1", "old-2"] {
            stage
                .retry
                .record_failed_run(job, 0, RunKind::Completion, "failure");
        }
        Ok(())
    })
    .unwrap();
}

#[test]
#[serial_test::serial]
fn a_rejected_run_keeps_every_line_of_its_reason_and_clears_the_counter() {
    let fx = Fixture::new(StageType::Standard, 1);
    charge_two_earlier_runs(&fx);
    let record = fx.passed();
    leave_untracked_input(&fx);

    assert!(matches!(fx.apply(&record), Ok(Applied::Recorded)));

    let text = rejection_text(&fx, &record).expect("rejection.txt");
    let lines: Vec<_> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text:?}");
    assert!(
        lines[0].ends_with("untracked completion input 'first"),
        "{text:?}"
    );
    assert_eq!(lines[1], "second\tcolumn");
    assert!(lines[2].starts_with("third.txt': commit"), "{text:?}");
    fx.assert_rejected(&record);
    let retry = fx.load_stage().retry;
    assert_eq!(retry.failed_runs, 0);
    assert_eq!(retry.failed_runs_fingerprint, None);
    assert_eq!(retry.failed_runs_job, Some(record.id.clone()));
}

#[test]
#[serial_test::serial]
fn the_rejection_file_is_written_before_the_checkpoint() {
    let fx = Fixture::new(StageType::Standard, 1);
    let record = fx.passed();
    fx.commit_empty();
    let dir = store::job_dir(&fx.work_dir, STAGE, &record.id).unwrap();
    fs::create_dir_all(dir.join(REJECTION_FILE)).unwrap();

    assert!(fx.apply(&record).is_err());

    assert!(fx.checkpoint().is_none());
    assert!(!fx.marked(&record));
}

/// A passing result with one criterion held from an earlier job and one run.
fn passed_with_a_held_criterion(fx: &Fixture) -> JobRecord {
    let record = fx.record(JobKind::Complete, JobState::Passed);
    let origins = [
        ("acceptance-0", RunOrigin::Kept),
        ("acceptance-1", RunOrigin::Ran),
    ];
    let criteria = origins.map(|(label, origin)| CriterionOutcome {
        label: label.to_string(),
        passed: true,
        summary: label.to_string(),
        log: None,
        duration_ms: None,
        origin: Some(origin),
    });
    let result = JobResult {
        job_id: record.id.clone(),
        head: record.head.clone(),
        passed: true,
        criteria: criteria.to_vec(),
        error: None,
        policy_hash: Some(fx.policy()),
    };
    store::save_result(&fx.work_dir, STAGE, &result).unwrap();
    record
}

#[test]
#[serial_test::serial]
fn a_held_outcome_is_recorded_as_held_in_the_checkpoint() {
    let fx = Fixture::new(StageType::Standard, 1);
    let record = passed_with_a_held_criterion(&fx);

    assert!(matches!(fx.apply(&record), Ok(Applied::Completed { .. })));

    let held: Vec<_> = fx
        .latest()
        .verification
        .criteria
        .iter()
        .map(|criterion| (criterion.id.clone(), criterion.held))
        .collect();
    assert_eq!(
        held,
        [
            ("acceptance-0".to_string(), true),
            ("acceptance-1".to_string(), false)
        ]
    );
}

#[test]
#[serial_test::serial]
fn a_failure_applied_again_is_charged_once() {
    let fx = Fixture::new(StageType::Standard, 1);
    let outcomes = [("acceptance-0", false)];
    let record = fx.finished(JobKind::Complete, JobState::Failed, &outcomes);
    fx.apply(&record).unwrap();
    let dir = store::job_dir(&fx.work_dir, STAGE, &record.id).unwrap();
    fs::remove_file(dir.join(APPLIED_MARKER)).unwrap();

    fx.apply(&record).unwrap();

    assert_eq!(fx.load_stage().retry.failed_runs, 1);
}
