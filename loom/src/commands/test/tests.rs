//! Unit tests for `loom test` (`commands/test/{request,wait,report}.rs`).

use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use chrono::{DateTime, TimeZone, Utc};
use tempfile::TempDir;

use super::execute_in;
use super::report::render;
use super::request::{
    claim_marker, open_request_dir_fd, take_pending_marker, worktree_root, write_pending_marker,
    write_request, PendingMarker,
};
use super::wait::{await_answer_with, Answer};
use crate::git::worktree::TEST_REQUEST_DIR;
use crate::host_verify::test_jobs::wire::{self, ClaimNote, RequestFile};
use crate::host_verify::test_jobs::{save_record, save_result, TestResult, TestState};
use crate::host_verify::{new_job_id, JobKind, JobRecord, JobState};
use crate::relay::new_request_id;
use crate::test_git::{git, TestRepo};
use crate::verify::criteria::CachePolicy;

/// A synthetic linked stage worktree `.worktrees/s1` with a regular `.git` file.
fn fake_worktree() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let wt = dir.path().join(".worktrees/s1");
    fs::create_dir_all(&wt).unwrap();
    fs::write(wt.join(".git"), "gitdir: /nonexistent\n").unwrap();
    (dir, wt.canonicalize().unwrap())
}

fn req_file(argv: &[&str]) -> RequestFile {
    RequestFile {
        argv: argv.iter().map(|s| s.to_string()).collect(),
        dir: String::new(),
        timeout_secs: None,
    }
}

fn exited_result(code: Option<i32>, output: &str) -> TestResult {
    TestResult {
        state: TestState::Exited,
        exit_code: code,
        started_at: Some(Utc::now()),
        finished_at: Some(Utc::now()),
        duration_ms: Some(1500),
        waited_ms: 0,
        output: output.to_string(),
        log: None,
        reason: None,
    }
}

fn write_result_file(wt: &Path, id: &str, result: &TestResult) {
    let dir = wt.join(TEST_REQUEST_DIR);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join(wire::result_name(id)),
        serde_json::to_vec(result).unwrap(),
    )
    .unwrap();
}

fn request_ids_in(wt: &Path) -> Vec<String> {
    let dir = wt.join(TEST_REQUEST_DIR);
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|name| wire::request_id_of(&name).map(str::to_string))
        .collect()
}

fn short_run(cwd: &Path, cmd: &[&str]) -> (String, i32) {
    let words: Vec<String> = cmd.iter().map(|s| s.to_string()).collect();
    execute_in(cwd, None, &words, |root, id| {
        await_answer_with(
            root,
            id,
            Duration::from_millis(40),
            Duration::from_millis(200),
            Duration::from_millis(5),
        )
    })
}

#[test]
fn the_worktree_root_is_found_from_a_subdirectory() {
    let (_tmp, wt) = fake_worktree();
    let nested = wt.join("crates/api/src");
    fs::create_dir_all(&nested).unwrap();
    assert_eq!(worktree_root(&wt).unwrap(), wt);
    assert_eq!(worktree_root(&nested).unwrap(), wt);
}

#[test]
fn outside_a_worktree_the_command_is_refused_locally() {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().join("repo");
    fs::create_dir_all(repo.join(".git")).unwrap();
    assert!(worktree_root(&repo).is_err());

    let (text, code) = short_run(&repo, &["true"]);
    assert_eq!(code, 125);
    assert!(text.starts_with("Test job: refused: "), "{text}");
    assert!(text.contains(".worktrees/<stage>/"), "{text}");
    assert!(!repo.join(TEST_REQUEST_DIR).exists());
}

#[test]
fn a_request_is_written_whole_under_its_final_name() {
    let (_tmp, wt) = fake_worktree();
    let file = req_file(&["cargo", "test", "foo"]);
    let id = write_request(&wt, &file).unwrap();
    let dir = wt.join(TEST_REQUEST_DIR);
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, [wire::request_name(&id)]);
    let path = dir.join(wire::request_name(&id));
    let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let parsed: RequestFile = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(parsed.argv, file.argv);
    assert_eq!(parsed.dir, file.dir);
    assert_eq!(parsed.timeout_secs, file.timeout_secs);
}

#[test]
fn a_symlinked_request_directory_is_refused() {
    let (tmp, wt) = fake_worktree();
    let target = tmp.path().join("outside");
    fs::create_dir_all(&target).unwrap();
    symlink(&target, wt.join(TEST_REQUEST_DIR)).unwrap();

    assert!(write_request(&wt, &req_file(&["true"])).is_err());
    let (text, code) = short_run(&wt, &["true"]);
    assert_eq!(code, 125);
    assert!(text.starts_with("Test job: refused: "), "{text}");
    assert!(fs::read_dir(&target).unwrap().next().is_none());
}

#[test]
fn the_same_command_resumes_its_pending_job() {
    let (_tmp, wt) = fake_worktree();
    let (first_text, first_code) = short_run(&wt, &["pytest", "t.py"]);
    assert_eq!(first_code, 75);
    let ids = request_ids_in(&wt);
    assert_eq!(ids.len(), 1);
    assert!(first_text.contains(&ids[0]));

    write_result_file(&wt, &ids[0], &exited_result(Some(0), "passed"));
    let (second_text, second_code) = short_run(&wt, &["pytest", "t.py"]);
    assert_eq!(second_code, 0);
    assert_eq!(second_text.lines().next(), Some("Test job: exited 0"));
    assert_eq!(request_ids_in(&wt).len(), 1, "no second request written");
}

#[test]
fn a_finished_job_is_not_reused() {
    let (_tmp, wt) = fake_worktree();
    let (_t1, c1) = short_run(&wt, &["true"]);
    assert_eq!(c1, 75);
    let first_id = request_ids_in(&wt).pop().unwrap();
    let dir = wt.join(TEST_REQUEST_DIR);
    fs::write(dir.join(wire::claimed_name(&first_id)), "{}").unwrap();
    fs::write(dir.join(wire::log_name(&first_id)), "log-bytes").unwrap();
    write_result_file(&wt, &first_id, &exited_result(Some(0), ""));

    let (_t2, c2) = short_run(&wt, &["true"]);
    assert_eq!(c2, 0);
    assert!(!dir.join(wire::result_name(&first_id)).exists());
    assert!(!dir.join(wire::claimed_name(&first_id)).exists());
    assert!(dir.join(wire::log_name(&first_id)).exists(), "log kept");

    // Next call starts a brand new job.
    let (_t3, c3) = short_run(&wt, &["true"]);
    assert_eq!(c3, 75);
    let ids = request_ids_in(&wt);
    assert_eq!(ids.len(), 2);
    assert!(ids.iter().any(|id| id != &first_id));
}

#[test]
fn two_callers_of_one_command_get_a_job_each() {
    let (_tmp, wt) = fake_worktree();
    let file = req_file(&["go", "test", "./pkg"]);
    let first_id = write_request(&wt, &file).unwrap();

    // First caller has not returned pending, so no marker exists: second writes its own.
    let (_text, code) = short_run(&wt, &["go", "test", "./pkg"]);
    assert_eq!(code, 75);
    let ids = request_ids_in(&wt);
    assert_eq!(ids.len(), 2);
    assert!(ids.contains(&first_id));
}

#[test]
fn one_marker_is_taken_by_one_caller() {
    let (_tmp, wt) = fake_worktree();
    let (_t1, c1) = short_run(&wt, &["echo", "hi"]);
    assert_eq!(c1, 75);
    let marked_id = request_ids_in(&wt).pop().unwrap();
    let digest = wire::command_digest(&req_file(&["echo", "hi"]));

    let first_take = take_pending_marker(&wt, &digest).unwrap();
    let second_take = take_pending_marker(&wt, &digest).unwrap();
    assert_eq!(first_take.unwrap().id, marked_id);
    assert!(second_take.is_none());

    // A caller arriving after the marker was taken writes a new request.
    let (_t2, c2) = short_run(&wt, &["echo", "hi"]);
    assert_eq!(c2, 75);
    assert_eq!(request_ids_in(&wt).len(), 2);
}

#[test]
fn a_killed_caller_leaves_nothing_to_resume() {
    let (_tmp, wt) = fake_worktree();
    let id = write_request(&wt, &req_file(&["echo", "hi"])).unwrap();
    let dir = wt.join(TEST_REQUEST_DIR);
    fs::write(dir.join(wire::claimed_name(&id)), "{}").unwrap();
    write_result_file(&wt, &id, &exited_result(Some(0), "old"));

    let (_text, code) = short_run(&wt, &["echo", "hi"]);
    assert_eq!(code, 75);
    assert_eq!(request_ids_in(&wt).len(), 2);
}

#[test]
fn a_marker_whose_job_left_no_name_is_ignored() {
    let (_tmp, wt) = fake_worktree();
    let file = req_file(&["echo", "hi"]);
    let digest = wire::command_digest(&file);
    fs::create_dir_all(wt.join(TEST_REQUEST_DIR)).unwrap();
    let marker = PendingMarker {
        id: new_request_id(),
        requested_at: Utc::now(),
    };
    write_pending_marker(&wt, &digest, &marker).unwrap();

    assert!(take_pending_marker(&wt, &digest).unwrap().is_none());
    let (_text, code) = short_run(&wt, &["echo", "hi"]);
    assert_eq!(code, 75);
    let ids = request_ids_in(&wt);
    assert_eq!(ids.len(), 1);
    assert_ne!(ids[0], marker.id);
}

#[test]
fn a_marker_of_a_running_job_is_followed_after_31_minutes() {
    let (_tmp, wt) = fake_worktree();
    let file = req_file(&["make", "slow"]);
    let digest = wire::command_digest(&file);
    let id = new_request_id();
    let dir = wt.join(TEST_REQUEST_DIR);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(wire::claimed_name(&id)), "{}").unwrap();
    let old = Utc::now() - chrono::Duration::minutes(31);
    let marker = PendingMarker {
        id: id.clone(),
        requested_at: old,
    };
    write_pending_marker(&wt, &digest, &marker).unwrap();

    let taken = take_pending_marker(&wt, &digest).unwrap().unwrap();
    assert_eq!(taken.id, id);
    assert_eq!(taken.requested_at, old);
}

#[test]
fn a_taken_marker_is_not_an_aged_temporary_name() {
    let (_tmp, wt) = fake_worktree();
    let dir = wt.join(TEST_REQUEST_DIR);
    fs::create_dir_all(&dir).unwrap();
    let name = wire::pending_name(&wire::command_digest(&req_file(&["true"])));
    let marker = fs::File::create(dir.join(&name)).unwrap();
    marker
        .set_modified(SystemTime::now() - Duration::from_secs(31 * 60))
        .unwrap();

    let taken = claim_marker(&open_request_dir_fd(&wt).unwrap(), &name).unwrap();
    let modified = fs::metadata(dir.join(taken)).unwrap().modified().unwrap();
    assert!(modified.elapsed().unwrap_or_default() < Duration::from_secs(60));
}

fn write_running_job_record(work_dir: &Path, stage_id: &str, request_id: &str) -> String {
    let job_id = new_job_id();
    let record = JobRecord {
        id: job_id.clone(),
        submission_order: 0,
        stage_id: stage_id.to_string(),
        session_id: String::new(),
        kind: JobKind::Test,
        head: String::new(),
        tree_digest: String::new(),
        cache: CachePolicy::default(),
        criteria: None,
        contracts: false,
        at_base: false,
        state: JobState::Running,
        requests: vec![request_id.to_string()],
        queued_at: Utc::now(),
        started_at: Some(Utc::now()),
        finished_at: None,
        pid: None,
        detail: None,
    };
    save_record(work_dir, &record).unwrap();
    job_id
}

#[test]
fn a_published_result_of_a_job_still_running_is_not_an_answer() {
    let (tmp, wt) = fake_worktree();
    let id = new_request_id();
    let running = TestResult {
        state: TestState::Running,
        ..exited_result(None, "")
    };
    write_result_file(&wt, &id, &running);
    let poll = || {
        await_answer_with(
            &wt,
            &id,
            Duration::from_millis(30),
            Duration::from_secs(5),
            Duration::from_millis(5),
        )
    };
    assert!(matches!(poll(), Answer::Pending { .. }));

    let work_dir = tmp.path().join(".loom/work");
    fs::create_dir_all(&work_dir).unwrap();
    fs::create_dir_all(wt.join(".loom")).unwrap();
    symlink(&work_dir, wt.join(".loom/work")).unwrap();
    let job_id = write_running_job_record(&work_dir, "s1", &id);
    let note = ClaimNote {
        stage_id: "s1".to_string(),
        job_id,
    };
    fs::write(
        wt.join(TEST_REQUEST_DIR).join(wire::claimed_name(&id)),
        serde_json::to_vec(&note).unwrap(),
    )
    .unwrap();
    write_result_file(&wt, &id, &exited_result(Some(0), "forged"));
    assert!(matches!(poll(), Answer::Pending { .. }));
}

#[test]
fn a_project_that_tracks_the_directory_is_refused_locally() {
    let tmp = TempDir::new().unwrap();
    let repo = tmp.path().canonicalize().unwrap();
    TestRepo::builder().no_seed().init_in(&repo);
    git(&repo, &["commit", "--allow-empty", "-qm", "seed"]);
    let wt = repo.join(".worktrees/s1");
    git(
        &repo,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "loom/s1",
            wt.to_str().unwrap(),
        ],
    );
    fs::create_dir_all(wt.join(TEST_REQUEST_DIR)).unwrap();
    fs::write(wt.join(TEST_REQUEST_DIR).join("keep.txt"), "x").unwrap();
    git(&wt, &["add", "-f", ".loom-test/keep.txt"]);
    git(&wt, &["commit", "-qm", "track request dir"]);

    let (text, code) = short_run(&wt, &["true"]);
    assert_eq!(code, 125);
    assert!(text.contains("this project tracks .loom-test/"), "{text}");
    assert!(request_ids_in(&wt).is_empty());
}

#[test]
fn a_resumed_answer_says_when_it_was_requested() {
    let (_tmp, wt) = fake_worktree();
    let file = req_file(&["echo", "hi"]);
    let digest = wire::command_digest(&file);
    let id = new_request_id();
    let when: DateTime<Utc> = Utc.with_ymd_and_hms(2026, 12, 22, 9, 8, 7).unwrap();
    write_result_file(&wt, &id, &exited_result(Some(0), "ok"));
    write_pending_marker(
        &wt,
        &digest,
        &PendingMarker {
            id,
            requested_at: when,
        },
    )
    .unwrap();

    let (text, code) = short_run(&wt, &["echo", "hi"]);
    assert_eq!(code, 0);
    assert!(
        text.contains(
            "Requested at 09:08:07 UTC by an earlier call; \
             a file changed since then is not in this result."
        ),
        "{text}"
    );
}

#[test]
fn a_resumed_unclaimed_request_waits_its_grace_again() {
    let (_tmp, wt) = fake_worktree();
    let file = req_file(&["echo", "slow"]);
    let digest = wire::command_digest(&file);
    let id = write_request(&wt, &file).unwrap();
    let old = Utc::now() - chrono::Duration::minutes(2);
    write_pending_marker(
        &wt,
        &digest,
        &PendingMarker {
            id,
            requested_at: old,
        },
    )
    .unwrap();

    let started = Instant::now();
    let words = vec!["echo".to_string(), "slow".to_string()];
    let (text, code) = execute_in(&wt, None, &words, |root, id| {
        await_answer_with(
            root,
            id,
            Duration::from_secs(5),
            Duration::from_millis(80),
            Duration::from_millis(10),
        )
    });
    assert_eq!(code, 75);
    assert!(started.elapsed() >= Duration::from_millis(70));
    assert!(text.contains("no daemon claimed"), "{text}");
}

fn ended_answer(id: &str, result: TestResult) -> Answer {
    Answer::Ended {
        id: id.to_string(),
        result,
        requested_at: None,
        log: None,
    }
}

/// The result of a job that ended in `state` with no exit code.
fn ended_without_code(state: TestState, reason: Option<&str>) -> TestResult {
    TestResult {
        state,
        reason: reason.map(str::to_string),
        ..exited_result(None, "")
    }
}

#[test]
fn render_prints_each_first_line_and_exit_code() {
    let id = new_request_id();
    let timed_out = TestResult {
        duration_ms: Some(400),
        ..ended_without_code(TestState::TimedOut, None)
    };
    let refused = ended_without_code(TestState::Refused, Some("bad dir"));
    let cancelled = ended_without_code(TestState::Cancelled, Some("stopped"));
    let pending_line = format!("Test job: pending ({id})");
    let cases = [
        (
            ended_answer(&id, exited_result(Some(0), "")),
            "Test job: exited 0",
            0,
        ),
        (
            ended_answer(&id, timed_out),
            "Test job: timed out after 1 s",
            124,
        ),
        (
            ended_answer(&id, refused),
            "Test job: refused: bad dir",
            125,
        ),
        (
            ended_answer(&id, cancelled),
            "Test job: cancelled: stopped",
            125,
        ),
        (
            Answer::Pending {
                id: id.clone(),
                note: None,
            },
            pending_line.as_str(),
            75,
        ),
    ];
    for (answer, expected_first, expected_code) in cases {
        let (text, code) = render(&answer);
        assert_eq!(text.lines().next(), Some(expected_first));
        assert_eq!(code, expected_code);
    }
}

#[test]
fn render_never_exits_zero_for_a_non_zero_command() {
    for raw in [None, Some(1), Some(2), Some(256), Some(-256), Some(-1)] {
        let answer = Answer::Ended {
            id: new_request_id(),
            result: exited_result(raw, ""),
            requested_at: None,
            log: None,
        };
        let (_text, code) = render(&answer);
        assert_ne!(code & 0xff, 0, "raw={raw:?} produced exit code {code}");
    }
}

#[test]
fn an_unclaimed_request_is_pending_after_the_grace() {
    let (_tmp, wt) = fake_worktree();
    let id = write_request(&wt, &req_file(&["true"])).unwrap();
    let started = Instant::now();
    let ans = await_answer_with(
        &wt,
        &id,
        Duration::from_secs(5),
        Duration::from_millis(60),
        Duration::from_millis(10),
    );
    assert!(started.elapsed() < Duration::from_secs(2));
    match ans {
        Answer::Pending { id: got, note } => {
            assert_eq!(got, id);
            assert!(
                note.as_deref()
                    .is_some_and(|n| n.contains("no daemon claimed")),
                "{note:?}"
            );
        }
        other => panic!("expected Pending, got {other:?}"),
    }
}

/// A passed job of stage `s1` under the worktree's state root, started by `request_id`.
fn passed_job(wt: &Path, request_id: &str) -> String {
    let work_dir = wt.join(".loom/work");
    fs::create_dir_all(&work_dir).unwrap();
    let record = JobRecord {
        id: new_job_id(),
        submission_order: 0,
        stage_id: "s1".to_string(),
        session_id: String::new(),
        kind: JobKind::Test,
        head: String::new(),
        tree_digest: String::new(),
        cache: CachePolicy::default(),
        criteria: None,
        contracts: false,
        at_base: false,
        state: JobState::Passed,
        requests: vec![request_id.to_string()],
        queued_at: Utc::now(),
        started_at: Some(Utc::now()),
        finished_at: Some(Utc::now()),
        pid: None,
        detail: None,
    };
    save_record(&work_dir, &record).unwrap();
    save_result(&work_dir, "s1", &record.id, &exited_result(Some(0), "")).unwrap();
    record.id
}

#[test]
fn a_claim_note_that_names_another_requests_job_is_not_answered_from_it() {
    let (_tmp, wt) = fake_worktree();
    let id = new_request_id();
    write_result_file(&wt, &id, &exited_result(Some(1), "failed"));
    let claim_for = |job_id: String| {
        let note = ClaimNote {
            stage_id: "s1".to_string(),
            job_id,
        };
        let path = wt.join(TEST_REQUEST_DIR).join(wire::claimed_name(&id));
        fs::write(path, serde_json::to_vec(&note).unwrap()).unwrap();
    };
    let exit_of = || {
        let zero = Duration::ZERO;
        render(&await_answer_with(&wt, &id, zero, zero, zero)).1
    };

    claim_for(passed_job(&wt, &new_request_id()));
    assert_eq!(exit_of(), 1, "another request's pass is not this one's");

    claim_for(passed_job(&wt, &id));
    assert_eq!(exit_of(), 0, "this request's record decides");
}

#[test]
fn a_pending_answer_says_when_its_marker_could_not_be_saved() {
    let (_tmp, wt) = fake_worktree();
    let words = vec!["true".to_string()];
    let digest = wire::command_digest(&req_file(&["true"]));
    let (text, code) = execute_in(&wt, None, &words, |root, id| {
        // A directory that holds a file is one no rename can replace.
        let marker = root
            .join(TEST_REQUEST_DIR)
            .join(wire::pending_name(&digest));
        fs::create_dir_all(&marker).unwrap();
        fs::write(marker.join("held"), "").unwrap();
        Answer::Pending {
            id: id.to_string(),
            note: None,
        }
    });
    assert_eq!(code, 75);
    assert!(text.starts_with("Test job: pending ("), "{text}");
    assert!(!text.contains("to keep waiting for this job"), "{text}");
    assert!(text.contains("starts a new job"), "{text}");
}

#[test]
fn an_exit_without_a_code_names_none() {
    let answer = ended_answer(&new_request_id(), exited_result(None, ""));
    let (text, code) = render(&answer);
    assert_eq!(
        text.lines().next(),
        Some("Test job: exited without an exit code")
    );
    assert_eq!(code, 1);
}
