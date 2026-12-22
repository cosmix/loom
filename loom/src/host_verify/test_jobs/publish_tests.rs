//! What the daemon writes into a request directory any worker of the stage can write. The
//! fixture pins `HOME`, so each test that builds one is serial.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use chrono::Utc;
use serial_test::serial;

use super::super::{
    job_dir, load_job_file, save_job_file, save_record, save_request, save_result, TestRequest,
    TESTS_DIR,
};
use super::*;
use crate::git::worktree::TEST_REQUEST_DIR;
use crate::host_verify::child::SUMMARY_MAX_BYTES;
use crate::host_verify::store::VERIFICATION_DIR;
use crate::host_verify::tests_complete_support::{Fixture, STAGE};
use crate::host_verify::{new_job_id, JobKind, JobState};
use crate::models::stage::StageType;
use crate::relay::new_request_id;

const OVER_CAP: &str = "over its cap";

/// A stage with an empty request directory.
fn fixture() -> (Fixture, PathBuf) {
    let fx = Fixture::new(StageType::Standard, 2);
    let dir = fx.worktree.join(TEST_REQUEST_DIR);
    fs::create_dir(&dir).expect("create the request directory");
    (fx, dir)
}

fn exited(code: i32, output: &str) -> TestResult {
    TestResult {
        state: TestState::Exited,
        exit_code: Some(code),
        started_at: Some(Utc::now()),
        finished_at: Some(Utc::now()),
        duration_ms: Some(5),
        waited_ms: 0,
        output: output.to_string(),
        log: None,
        reason: None,
    }
}

/// A job that exited 3 and printed `the log`, settled by the runner; returns its id.
fn ended_job(fx: &Fixture, requests: &[&str]) -> String {
    let now = Utc::now();
    let record = JobRecord {
        id: new_job_id(),
        submission_order: 0,
        stage_id: STAGE.to_string(),
        session_id: String::new(),
        kind: JobKind::Test,
        head: String::new(),
        tree_digest: String::new(),
        cache: Default::default(),
        criteria: None,
        contracts: false,
        at_base: false,
        state: JobState::Failed,
        requests: requests.iter().map(|id| id.to_string()).collect(),
        queued_at: now,
        started_at: Some(now),
        finished_at: Some(now),
        pid: None,
        detail: None,
    };
    let request = TestRequest {
        stage_id: STAGE.to_string(),
        command: "false".to_string(),
        dir: PathBuf::new(),
        timeout_secs: 60,
        tag: None,
        exclusive: false,
    };
    save_request(&fx.work_dir, STAGE, &record.id, &request).unwrap();
    save_result(&fx.work_dir, STAGE, &record.id, &exited(3, "out")).unwrap();
    save_job_file(&fx.work_dir, STAGE, &record.id, LOG_FILE, b"the log\n").unwrap();
    save_record(&fx.work_dir, &record).unwrap();
    record.id
}

fn publish(fx: &Fixture) -> usize {
    publish_ended(&fx.work_dir, &fx.repo, &[STAGE.to_string()])
}

fn is_marked(fx: &Fixture, job_id: &str) -> bool {
    load_job_file(&fx.work_dir, STAGE, job_id, PUBLISHED)
        .unwrap()
        .is_some()
}

fn refusals(fx: &Fixture) -> String {
    let tests = fx.work_dir.join(VERIFICATION_DIR).join(STAGE);
    fs::read_to_string(tests.join(TESTS_DIR).join("refusals.jsonl")).unwrap_or_default()
}

fn names(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).unwrap();
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn published_result(dir: &Path, id: &str) -> TestResult {
    let bytes = fs::read(dir.join(wire::result_name(id))).expect("the published result");
    serde_json::from_slice(&bytes).expect("a TestResult")
}

#[test]
#[serial]
fn an_ended_job_is_published_once() {
    let (fx, dir) = fixture();
    let id = new_request_id();
    let job = ended_job(&fx, &[&id]);

    assert_eq!(publish(&fx), 1);

    assert_eq!(published_result(&dir, &id).exit_code, Some(3));
    let log = fs::read_to_string(dir.join(wire::log_name(&id))).unwrap();
    assert_eq!(log, "the log\n");
    assert!(is_marked(&fx, &job));
    assert_eq!(names(&dir).len(), 2, "no temporary file is left");

    fs::remove_file(dir.join(wire::result_name(&id))).unwrap();
    assert_eq!(publish(&fx), 0);
    assert!(!dir.join(wire::result_name(&id)).exists());
    assert_eq!(refusals(&fx), "");
}

#[test]
#[serial]
fn a_planted_result_symlink_is_not_followed_and_is_recorded() {
    let (fx, dir) = fixture();
    let id = new_request_id();
    let job = ended_job(&fx, &[&id]);
    let target = fx.repo.join("outside.txt");
    let name = dir.join(wire::result_name(&id));
    symlink(&target, &name).unwrap();

    assert_eq!(publish(&fx), 1);

    assert!(!target.exists(), "the link was not written through");
    assert_eq!(fs::read_link(&name).unwrap(), target);
    let refusals = refusals(&fx);
    assert!(refusals.contains(&id) && refusals.contains("not overwritten"));
    assert!(is_marked(&fx, &job), "the job counts as answered");
}

#[test]
#[serial]
fn a_planted_regular_file_is_not_overwritten() {
    let (fx, dir) = fixture();
    let id = new_request_id();
    ended_job(&fx, &[&id]);
    for name in [wire::result_name(&id), wire::log_name(&id)] {
        fs::write(dir.join(name), "planted").unwrap();
    }

    assert_eq!(publish(&fx), 1);

    for name in [wire::result_name(&id), wire::log_name(&id)] {
        assert_eq!(fs::read_to_string(dir.join(&name)).unwrap(), "planted");
        assert!(refusals(&fx).contains(&name), "{name}");
    }
}

#[test]
#[serial]
fn a_log_whose_result_cannot_be_written_is_taken_back() {
    let (fx, dir) = fixture();
    let handle = dir::open_request_dir(&fx.repo, &fx.worktree)
        .unwrap()
        .unwrap();
    // The log's name fits the file system's limit and the result's does not.
    let id = "a".repeat(245);
    let result = exited(0, "");
    let send = || {
        answer(
            &handle,
            &fx.work_dir,
            STAGE,
            &id,
            &result,
            Some(b"the log\n"),
        )
    };

    assert!(send().is_err());
    assert!(names(&dir).is_empty(), "the next attempt finds no log");
    assert_eq!(refusals(&fx), "");

    let planted = dir.join(wire::log_name(&id));
    fs::write(&planted, "planted").unwrap();
    assert!(send().is_err());
    assert_eq!(fs::read_to_string(&planted).unwrap(), "planted");
    assert!(refusals(&fx).contains("not overwritten"));
}

#[test]
#[serial]
fn a_job_from_a_host_caller_is_never_published() {
    let (fx, dir) = fixture();
    let host = ended_job(&fx, &[]);
    let foreign = ended_job(&fx, &["../../escape"]);

    assert_eq!(publish(&fx), 0);

    assert!(names(&dir).is_empty());
    assert!(!is_marked(&fx, &host) && !is_marked(&fx, &foreign));
}

#[test]
#[serial]
fn old_published_files_are_pruned() {
    let (fx, dir) = fixture();
    let old = wire::result_name(&new_request_id());
    let aged = SystemTime::now() - Duration::from_secs(31 * 60);
    for name in [old.as_str(), "notes.txt"] {
        let file = fs::File::create(dir.join(name)).unwrap();
        file.set_modified(aged).expect("age the file");
    }
    let id = new_request_id();
    ended_job(&fx, &[&id]);

    assert_eq!(publish(&fx), 1);

    assert!(!dir.join(old).exists(), "an old answer is removed");
    assert!(dir.join("notes.txt").exists(), "a project's file stays");
    assert!(dir.join(wire::result_name(&id)).exists());
}

/// Publish into `dir` as it stands and expect the result without the log copy.
fn assert_log_withheld(fx: &Fixture, dir: &Path) {
    let id = new_request_id();
    let job = ended_job(fx, &[&id]);
    assert_eq!(publish(fx), 1);
    assert_eq!(published_result(dir, &id).exit_code, Some(3));
    assert!(!dir.join(wire::log_name(&id)).exists());
    assert!(refusals(fx).contains(OVER_CAP));
    let kept = job_dir(&fx.work_dir, STAGE, &job).unwrap().join(LOG_FILE);
    assert!(kept.exists(), "the full log stays under the state root");
}

#[test]
#[serial]
fn over_the_cap_only_the_result_is_published() {
    let (fx, dir) = fixture();
    for _ in 0..=DIR_MAX_FILES {
        fs::write(dir.join(wire::log_name(&new_request_id())), "x").unwrap();
    }
    assert_log_withheld(&fx, &dir);

    let (fx, dir) = fixture();
    let large = fs::File::create(dir.join(wire::log_name(&new_request_id()))).unwrap();
    large.set_len(DIR_MAX_BYTES + 1).unwrap();
    assert_log_withheld(&fx, &dir);
}

#[test]
#[serial]
fn a_symlinked_request_directory_is_not_written() {
    let (fx, dir) = fixture();
    let outside = fx.repo.join("outside");
    fs::create_dir(&outside).unwrap();
    fs::remove_dir(&dir).unwrap();
    symlink(&outside, &dir).unwrap();
    let job = ended_job(&fx, &[&new_request_id()]);

    assert_eq!(publish(&fx), 0);

    assert!(names(&outside).is_empty());
    assert!(refusals(&fx).contains("request directory"));
    assert!(is_marked(&fx, &job), "the job is not tried on every tick");
}

#[test]
#[serial]
fn a_job_without_a_request_directory_is_marked() {
    let (fx, dir) = fixture();
    fs::remove_dir(&dir).unwrap();
    let job = ended_job(&fx, &[&new_request_id()]);

    assert_eq!(publish(&fx), 0);

    assert!(is_marked(&fx, &job));
    assert!(!dir.exists());
}

#[test]
fn a_result_whose_escapes_pass_the_cap_is_cut_to_it() {
    let mut result = exited(1, &"\u{1}".repeat(SUMMARY_MAX_BYTES));
    result.reason = Some("\u{1}".repeat(SUMMARY_MAX_BYTES));

    let bytes = encode(&result).expect("encode the result");

    assert!(bytes.len() <= RESULT_MAX_BYTES, "{} bytes", bytes.len());
    let read: TestResult = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(read.exit_code, Some(1));
    assert!(!read.output.is_empty());
}
