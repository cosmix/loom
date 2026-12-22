use std::fs;
use std::os::unix::fs::symlink;

use super::*;
use crate::host_verify::{new_job_id, tests_runner_recovery::running_record};

const STAGE: &str = "stage-a";

fn record(state: JobState) -> JobRecord {
    let mut record = running_record(STAGE, None);
    record.kind = JobKind::Test;
    record.state = state;
    record.session_id.clear();
    record.head.clear();
    record.tree_digest.clear();
    record.requests.clear();
    if state == JobState::Queued {
        record.started_at = None;
    }
    record
}

fn request(timeout_secs: u64) -> TestRequest {
    TestRequest {
        stage_id: STAGE.into(),
        command: "true".into(),
        dir: ".".into(),
        timeout_secs,
        tag: Some("unit".into()),
        exclusive: false,
    }
}

#[test]
fn a_test_record_round_trips_under_the_tests_directory() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path();
    let record = record(JobState::Queued);

    save_record(work, &record).unwrap();
    assert_eq!(
        load_record(work, STAGE, &record.id).unwrap(),
        Some(record.clone())
    );
    assert!(work
        .join("verification/stage-a/tests")
        .join(&record.id)
        .join("record.json")
        .is_file());
    assert!(store::job_ids(work, STAGE).unwrap().is_empty());
}

#[test]
fn queued_lists_only_queued_test_jobs_and_leaves_the_slots_alone() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path();
    let first = record(JobState::Queued);
    let mut second = record(JobState::Queued);
    second.stage_id = "stage-b".into();
    for record in [&first, &second, &record(JobState::Running)] {
        save_record(work, record).unwrap();
    }

    let mut found = queued(work).unwrap();
    found.sort_by(|left, right| left.stage_id.cmp(&right.stage_id));
    assert_eq!(found, vec![first, second]);
    for stage_id in [STAGE, "stage-b"] {
        let stage = work.join("verification").join(stage_id);
        assert!(!stage.join("current.json").exists());
        assert!(!stage.join("pending.json").exists());
        assert_eq!(store::load_current(work, stage_id).unwrap(), None);
    }
}

/// Make a check of `state` requested by `request_id` the stage's current gate job.
fn current_check(work: &std::path::Path, state: JobState, request_id: &str) {
    let mut check = record(state);
    check.kind = JobKind::Check;
    check.requests = vec![request_id.to_string()];
    store::save_current(work, &check).unwrap();
}

#[test]
fn queued_holds_a_test_job_back_while_the_daemons_own_check_is_queued() {
    let dir = tempfile::tempdir().unwrap();
    let work = dir.path();
    let job = record(JobState::Queued);
    save_record(work, &job).unwrap();

    current_check(work, JobState::Queued, "autorun-0123");
    assert_eq!(queued(work).unwrap(), Vec::new(), "the check starts first");

    current_check(work, JobState::Running, "autorun-0123");
    assert_eq!(queued(work).unwrap(), vec![job.clone()]);

    current_check(work, JobState::Queued, "0123");
    assert_eq!(
        queued(work).unwrap(),
        vec![job],
        "somebody asked for this one"
    );
}

#[test]
fn running_lists_running_test_jobs() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path();
    let active = record(JobState::Running);
    save_record(work, &active).unwrap();
    save_record(work, &record(JobState::Queued)).unwrap();

    assert_eq!(running(work).unwrap(), vec![active]);
}

#[test]
fn a_corrupt_record_is_skipped_not_fatal() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path();
    let intact = record(JobState::Queued);
    let corrupt = record(JobState::Queued);
    save_record(work, &intact).unwrap();
    save_record(work, &corrupt).unwrap();
    let path = job_dir(work, STAGE, &corrupt.id).unwrap().join(RECORD_FILE);
    fs::write(&path, "not json").unwrap();

    assert!(load_record(work, STAGE, &corrupt.id).is_err());
    assert_eq!(queued(work).unwrap(), vec![intact]);
}

#[test]
fn an_unlistable_tests_directory_does_not_hide_other_stages() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path();
    let damaged_stage = work.join("verification/stage-b");
    fs::create_dir_all(&damaged_stage).unwrap();
    fs::write(damaged_stage.join(TESTS_DIR), b"not a directory").unwrap();
    let intact = record(JobState::Queued);
    save_record(work, &intact).unwrap();

    assert!(job_ids(work, "stage-b").is_err());
    assert_eq!(queued(work).unwrap(), vec![intact]);
}

#[test]
fn an_unsafe_stage_id_or_job_id_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path();
    let unsafe_stage = JobRecord {
        stage_id: "../outside".into(),
        ..record(JobState::Queued)
    };
    let unsafe_job = JobRecord {
        id: "../outside".into(),
        ..record(JobState::Queued)
    };
    for record in [unsafe_stage, unsafe_job] {
        assert!(job_dir(work, &record.stage_id, &record.id).is_err());
        assert!(save_record(work, &record).is_err());
        assert!(load_record(work, &record.stage_id, &record.id).is_err());
    }
    assert!(!work.join("verification").exists());
}

#[test]
fn a_symlinked_job_directory_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let work = root.path();
    let record = record(JobState::Queued);
    let job = job_dir(work, STAGE, &record.id).unwrap();
    fs::create_dir_all(job.parent().unwrap()).unwrap();
    let target = outside.path().join(RECORD_FILE);
    let original = serde_json::to_vec(&record).unwrap();
    fs::write(&target, &original).unwrap();
    symlink(outside.path(), job).unwrap();

    assert!(save_record(work, &record).is_err());
    assert!(load_record(work, STAGE, &record.id).is_err());
    assert!(job_ids(work, STAGE).unwrap().is_empty());
    assert_eq!(fs::read(target).unwrap(), original);
}

#[test]
fn a_record_of_another_kind_or_job_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path();
    let mut job = record(JobState::Queued);
    job.kind = JobKind::Check;
    assert!(save_record(work, &job).is_err());

    job.kind = JobKind::Test;
    save_record(work, &job).unwrap();
    let path = job_dir(work, STAGE, &job.id).unwrap().join(RECORD_FILE);
    let different = record(JobState::Queued);
    fs::write(path, serde_json::to_vec(&different).unwrap()).unwrap();

    assert!(load_record(work, STAGE, &job.id).is_err());
}

#[test]
fn request_and_result_round_trip() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path();
    let job = new_job_id();
    let request = request(60);
    let log = job_dir(work, STAGE, &job).unwrap().join(LOG_FILE);
    let result = TestResult {
        state: TestState::Exited,
        exit_code: Some(1),
        started_at: Some(Utc::now()),
        finished_at: Some(Utc::now()),
        duration_ms: Some(15),
        waited_ms: 20,
        output: "test failed".into(),
        log: Some(log),
        reason: None,
    };

    save_request(work, STAGE, &job, &request).unwrap();
    save_result(work, STAGE, &job, &result).unwrap();
    assert_eq!(load_request(work, STAGE, &job).unwrap(), Some(request));
    let bytes = load_job_file(work, STAGE, &job, "test-result.json")
        .unwrap()
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<TestResult>(&bytes).unwrap(),
        result
    );
}

#[test]
fn job_files_use_the_store_name_and_size_limits() {
    let root = tempfile::tempdir().unwrap();
    let work = root.path();
    let job = new_job_id();
    save_job_file(work, STAGE, &job, LOG_FILE, b"output").unwrap();
    assert_eq!(
        load_job_file(work, STAGE, &job, LOG_FILE).unwrap(),
        Some(b"output".to_vec())
    );
    for name in [
        "",
        ".lock",
        "a/b",
        "record.json",
        "result.json",
        REQUEST_FILE,
        RESULT_FILE,
    ] {
        assert!(
            save_job_file(work, STAGE, &job, name, b"output").is_err(),
            "{name:?}"
        );
    }
    let oversized = vec![0; MAX_LOG_BYTES + 1];
    assert!(save_job_file(work, STAGE, &job, LOG_FILE, &oversized).is_err());
    fs::write(
        job_dir(work, STAGE, &job).unwrap().join(LOG_FILE),
        oversized,
    )
    .unwrap();
    assert!(load_job_file(work, STAGE, &job, LOG_FILE).is_err());
}

#[test]
fn deadline_adds_the_margin_to_the_request_timeout() {
    let root = tempfile::tempdir().unwrap();
    let record = record(JobState::Queued);
    save_request(root.path(), STAGE, &record.id, &request(45)).unwrap();
    assert_eq!(deadline_secs(root.path(), &record).unwrap(), 165);
}

#[test]
fn deadline_without_a_request_is_an_error() {
    let root = tempfile::tempdir().unwrap();
    let record = record(JobState::Queued);
    save_record(root.path(), &record).unwrap();
    assert!(deadline_secs(root.path(), &record).is_err());
}
