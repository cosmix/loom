use chrono::Utc;
use serial_test::serial;

use super::recorded::{remember_run, RECORDED_FROM_FILE};
use super::{submit, submit_at_base, submit_contracts, SubmitRequest};
use crate::handoff::CompletionPhase;
use crate::host_verify::apply::Applied;
use crate::host_verify::digest::tree_digest;
use crate::host_verify::store;
use crate::host_verify::tests_complete_support::{Fixture, SESSION, STAGE};
use crate::host_verify::tests_submit::{joined, queued};
use crate::host_verify::{CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use crate::models::stage::{StageStatus, StageType};
use crate::verify::criteria::CachePolicy;

fn request<'a>(
    kind: JobKind,
    id: &'a str,
    head: &'a str,
    digest: &'a str,
    criterion: Option<usize>,
) -> SubmitRequest<'a> {
    SubmitRequest {
        stage_id: STAGE,
        session_id: SESSION,
        request_id: id,
        kind,
        head,
        tree_digest: digest,
        cache: CachePolicy::Use,
        criteria: criterion.map(|index| vec![index]),
    }
}

fn outcome(index: usize, passed: bool, origin: RunOrigin) -> CriterionOutcome {
    CriterionOutcome {
        label: format!("acceptance-{index}"),
        passed,
        summary: match (passed, origin) {
            (_, RunOrigin::Kept) => "held: passed in an earlier job",
            (true, _) => "passed",
            (false, _) => "failed",
        }
        .to_string(),
        log: None,
        duration_ms: None,
        origin: Some(origin),
    }
}

fn record_run(
    fx: &Fixture,
    kind: JobKind,
    criterion: Option<usize>,
    outcomes: Vec<CriterionOutcome>,
) -> (JobRecord, JobResult) {
    let head = fx.head();
    let digest = tree_digest(&fx.worktree).unwrap();
    let first = request(kind, "r1", &head, &digest, criterion);
    let mut source = queued(submit(&fx.work_dir, &first, Utc::now()).unwrap());
    let passed = outcomes.iter().all(|outcome| outcome.passed);
    source.state = if passed {
        JobState::Passed
    } else {
        JobState::Failed
    };
    source.started_at = Some(source.queued_at);
    source.finished_at = Some(Utc::now());
    store::save_current(&fx.work_dir, &source).unwrap();
    let result = JobResult {
        job_id: source.id.clone(),
        head,
        passed,
        criteria: outcomes,
        error: None,
        policy_hash: (kind == JobKind::Complete).then(|| fx.policy()),
    };
    store::save_result(&fx.work_dir, STAGE, &result).unwrap();
    remember_run(&fx.work_dir, &source).unwrap();
    (source, result)
}

#[test]
#[serial]
fn a_full_check_on_an_unchanged_tree_is_answered_without_a_run() {
    let fx = Fixture::new(StageType::Standard, 2);
    let (source, result) = record_run(
        &fx,
        JobKind::Check,
        None,
        vec![
            outcome(0, false, RunOrigin::Ran),
            outcome(1, true, RunOrigin::Kept),
        ],
    );
    let next = request(source.kind, "r2", &source.head, &source.tree_digest, None);

    let answer = joined(submit(&fx.work_dir, &next, Utc::now()).unwrap());

    assert_eq!(answer.state, JobState::Failed);
    assert_ne!(answer.id, source.id);
    assert_eq!(
        store::load_current(&fx.work_dir, STAGE).unwrap().as_ref(),
        Some(&answer)
    );
    assert!(store::load_pending(&fx.work_dir, STAGE).unwrap().is_none());
    assert_eq!(
        store::load_result(&fx.work_dir, STAGE, &answer.id).unwrap(),
        Some(JobResult {
            job_id: answer.id.clone(),
            ..result
        }),
    );
    assert!(
        store::load_job_file(&fx.work_dir, STAGE, &answer.id, RECORDED_FROM_FILE)
            .unwrap()
            .is_some()
    );
}

#[test]
#[serial]
fn a_criterion_check_is_answered_only_by_the_same_selection() {
    for (recorded, requested) in [
        (Some(0), Some(0)),
        (Some(0), Some(1)),
        (Some(0), None),
        (None, Some(0)),
    ] {
        let fx = Fixture::new(StageType::Standard, 2);
        let (source, _) = record_run(
            &fx,
            JobKind::Check,
            recorded,
            vec![outcome(0, true, RunOrigin::Ran)],
        );
        let next = request(
            source.kind,
            "r2",
            &source.head,
            &source.tree_digest,
            requested,
        );
        let submission = submit(&fx.work_dir, &next, Utc::now()).unwrap();

        if recorded == requested {
            assert_eq!(joined(submission).state, JobState::Passed);
        } else {
            assert_eq!(queued(submission).state, JobState::Queued);
        }
    }
}

#[test]
#[serial]
fn a_contracts_or_at_base_check_is_never_answered() {
    for criterion in [None, Some(0)] {
        let fx = Fixture::new(StageType::Standard, 2);
        let (source, _) = record_run(
            &fx,
            JobKind::Check,
            criterion,
            vec![outcome(0, true, RunOrigin::Ran)],
        );
        let next = request(
            source.kind,
            "r2",
            &source.head,
            &source.tree_digest,
            criterion,
        );
        let submission = if criterion.is_some() {
            submit_at_base(&fx.work_dir, &next, Utc::now())
        } else {
            submit_contracts(&fx.work_dir, &next, &[], Utc::now())
        };
        let job = queued(submission.unwrap());

        assert_eq!(job.state, JobState::Queued);
        assert_eq!(job.contracts, criterion.is_none());
        assert_eq!(job.at_base, criterion.is_some());
    }
}

#[test]
#[serial]
fn a_request_meeting_a_live_job_follows_the_live_rules() {
    let fx = Fixture::new(StageType::Standard, 2);
    let (source, _) = record_run(
        &fx,
        JobKind::Check,
        None,
        vec![outcome(0, true, RunOrigin::Ran)],
    );
    let forced = SubmitRequest {
        cache: CachePolicy::Refresh,
        ..request(
            source.kind,
            "forced",
            &source.head,
            &source.tree_digest,
            None,
        )
    };
    let mut live = queued(submit(&fx.work_dir, &forced, Utc::now()).unwrap());
    live.state = JobState::Running;
    live.started_at = Some(Utc::now());
    store::save_current(&fx.work_dir, &live).unwrap();
    let next = request(source.kind, "r2", &source.head, &source.tree_digest, None);

    let answer = joined(submit(&fx.work_dir, &next, Utc::now()).unwrap());

    assert_eq!(answer.id, live.id);
    assert_eq!(answer.state, JobState::Running);
    assert_eq!(answer.requests, ["forced", "r2"]);
}

#[test]
#[serial]
fn an_answered_completion_charges_no_failed_run() {
    let fx = Fixture::new(StageType::Standard, 2);
    let (source, _) = record_run(
        &fx,
        JobKind::Complete,
        None,
        vec![outcome(0, false, RunOrigin::Ran)],
    );
    assert_eq!(fx.apply(&source).unwrap(), Applied::Recorded);
    let retry = fx.load_stage().retry;
    assert_eq!(retry.failed_runs, 1);
    assert!(retry.applied_orders.contains(&source.submission_order));
    let next = request(source.kind, "r2", &source.head, &source.tree_digest, None);

    let answer = joined(submit(&fx.work_dir, &next, Utc::now()).unwrap());

    assert_eq!(answer.state, JobState::Failed);
    assert_eq!(answer.submission_order, source.submission_order);
    assert_eq!(fx.apply(&answer).unwrap(), Applied::Recorded);
    assert_eq!(fx.load_stage().retry.failed_runs, retry.failed_runs);
}

#[test]
#[serial]
fn an_answered_passing_completion_is_applied() {
    let fx = Fixture::new(StageType::Standard, 2);
    fx.record_review(false);
    let (source, _) = record_run(
        &fx,
        JobKind::Complete,
        None,
        vec![outcome(0, true, RunOrigin::Ran)],
    );
    let next = request(source.kind, "r2", &source.head, &source.tree_digest, None);

    let answer = joined(submit(&fx.work_dir, &next, Utc::now()).unwrap());

    assert_eq!(answer.state, JobState::Passed);
    match fx.apply(&answer).unwrap() {
        Applied::Completed { commit } => assert_eq!(commit, source.head),
        other => panic!("expected Completed, got {other:?}"),
    }
    let stage = fx.load_stage();
    assert_eq!(stage.status, StageStatus::Completed);
    assert_eq!(
        stage.completed_commit.as_deref(),
        Some(source.head.as_str())
    );
}

/// Apply `answers` answers to `source`, one request each, asserting that every
/// one is applied as `Recorded` and leaves the checkpoint with the source's one
/// observation and `repeats` repeats of its blocker, and no conflict.
fn assert_answers_add_no_observation(fx: &Fixture, source: &JobRecord, repeats: u32) {
    let before = fx.checkpoint().expect("the source's checkpoint");
    assert_eq!(before.observations.len(), 1);
    assert_eq!(before.repeat_count(), repeats);
    for index in 0..2 {
        let id = format!("answer-{index}");
        let next = request(source.kind, &id, &source.head, &source.tree_digest, None);
        let answer = joined(submit(&fx.work_dir, &next, Utc::now()).unwrap());
        assert_ne!(answer.id, source.id);
        assert_eq!(fx.apply(&answer).unwrap(), Applied::Recorded);
        let checkpoint = fx.checkpoint().unwrap();
        assert_eq!(checkpoint.observations.len(), 1, "answer {index}");
        assert_eq!(checkpoint.repeat_count(), repeats, "answer {index}");
        assert!(!checkpoint.conflict && !checkpoint.capacity_exhausted);
        assert_eq!(checkpoint.latest.unwrap().evidence_nonce, source.id);
    }
}

#[test]
#[serial]
fn answered_failed_completions_leave_one_observation() {
    let fx = Fixture::new(StageType::Standard, 2);
    let (source, _) = record_run(
        &fx,
        JobKind::Complete,
        None,
        vec![outcome(0, false, RunOrigin::Ran)],
    );
    assert_eq!(fx.apply(&source).unwrap(), Applied::Recorded);

    // A failed run is counted by the stage's `failed_runs`, not as a blocker.
    assert_answers_add_no_observation(&fx, &source, 0);

    assert_eq!(fx.load_stage().retry.failed_runs, 1);
}

#[test]
#[serial]
fn answered_daemon_rejected_completions_leave_one_observation() {
    let fx = Fixture::new(StageType::Standard, 2);
    // No review round is recorded: the review gate refuses the passing run.
    let (source, _) = record_run(
        &fx,
        JobKind::Complete,
        None,
        vec![outcome(0, true, RunOrigin::Ran)],
    );
    assert_eq!(fx.apply(&source).unwrap(), Applied::Recorded);
    assert_eq!(fx.latest().phase, CompletionPhase::DaemonRejected);

    assert_answers_add_no_observation(&fx, &source, 1);

    assert_eq!(fx.latest().phase, CompletionPhase::DaemonRejected);
    assert_eq!(fx.load_stage().status, StageStatus::Executing);
}
