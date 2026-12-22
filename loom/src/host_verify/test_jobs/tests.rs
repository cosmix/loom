//! The store side of a test job: what a caller reads of it, how a stage's live
//! ones end, what is kept, and the request file's bounds.

use chrono::TimeDelta;
use serial_test::serial;

use super::dir::{open_request_dir, record_refusal};
use super::wire::{self, RequestFile};
use super::*;
use crate::git::worktree::TEST_REQUEST_DIR;
use crate::host_verify::slot_wait::{save_slot_wait, SlotWait};
use crate::host_verify::tests_complete_support::{Fixture, STAGE};
use crate::host_verify::tests_runner_recovery::running_record;
use crate::models::stage::StageType;

const OTHER_STAGE: &str = "stage-b";

pub(super) fn request(command: &str) -> TestRequest {
    TestRequest {
        stage_id: STAGE.to_string(),
        command: command.to_string(),
        dir: PathBuf::new(),
        timeout_secs: 60,
        tag: None,
        exclusive: false,
    }
}

/// A test job of `stage_id` saved in `state`, started 5 s after it was queued
/// and, when ended, finished 2 s later, `age` ago.
pub(super) fn saved_job(
    work_dir: &Path,
    stage_id: &str,
    state: JobState,
    detail: Option<&str>,
    age: TimeDelta,
) -> JobRecord {
    let mut record = running_record(stage_id, None);
    let ended = Utc::now() - age;
    record.kind = JobKind::Test;
    record.state = state;
    record.detail = detail.map(str::to_string);
    record.requests.clear();
    record.queued_at = ended - TimeDelta::seconds(7);
    record.started_at = (state != JobState::Queued).then(|| ended - TimeDelta::seconds(2));
    record.finished_at = state.is_terminal().then_some(ended);
    save_record(work_dir, &record).expect("save the test record");
    record
}

fn job(work_dir: &Path, state: JobState, detail: Option<&str>) -> JobRecord {
    saved_job(work_dir, STAGE, state, detail, TimeDelta::zero())
}

fn result(work_dir: &Path, record: &JobRecord) -> TestResult {
    load_result(work_dir, STAGE, &record.id)
        .expect("load the result")
        .expect("the job exists")
}

fn child_wrote(work_dir: &Path, record: &JobRecord, exit_code: i32) {
    let result = TestResult {
        state: TestState::Exited,
        exit_code: Some(exit_code),
        started_at: record.started_at,
        finished_at: record.finished_at,
        duration_ms: Some(2_000),
        waited_ms: 0,
        output: "the output".to_string(),
        log: None,
        reason: None,
    };
    save_result(work_dir, STAGE, &record.id, &result).expect("save the child's result");
}

#[test]
fn load_result_derives_a_timeout_from_the_deadline_detail() {
    let root = tempfile::tempdir().unwrap();
    let detail = "deadline of 180 s passed";
    let record = job(root.path(), JobState::Failed, Some(detail));
    child_wrote(root.path(), &record, 0);
    let wait = SlotWait {
        waited_ms: 300,
        waiting_since: None,
    };
    save_slot_wait(root.path(), JobKind::Test, STAGE, &record.id, &wait).unwrap();

    let result = result(root.path(), &record);

    assert_eq!(result.state, TestState::TimedOut);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.duration_ms, Some(2_000));
    assert_eq!(result.waited_ms, 5_300, "queue wait plus slot wait");
}

#[test]
fn load_result_of_an_interrupted_job_is_cancelled_with_its_reason() {
    let root = tempfile::tempdir().unwrap();
    let detail = "daemon restarted during the run";
    let record = job(root.path(), JobState::Interrupted, Some(detail));
    child_wrote(root.path(), &record, 0);

    let result = result(root.path(), &record);

    assert_eq!(result.state, TestState::Cancelled);
    assert_eq!(result.exit_code, None);
    assert_eq!(result.reason.as_deref(), Some(detail));
}

#[test]
fn load_result_takes_the_childs_file_only_when_it_agrees_with_the_record() {
    let root = tempfile::tempdir().unwrap();
    let cases = [
        (JobState::Passed, 0, TestState::Exited),
        (JobState::Passed, 1, TestState::Cancelled),
        (JobState::Failed, 3, TestState::Exited),
        (JobState::Failed, 0, TestState::Cancelled),
    ];
    for (state, code, expected) in cases {
        let record = job(root.path(), state, None);
        child_wrote(root.path(), &record, code);
        let result = result(root.path(), &record);
        assert_eq!(result.state, expected, "{state:?} with exit code {code}");
        let kept = (expected == TestState::Exited).then_some(code);
        assert_eq!(result.exit_code, kept);
    }

    let record = job(root.path(), JobState::Passed, None);
    let file = job_dir(root.path(), STAGE, &record.id).unwrap();
    std::fs::write(file.join(RESULT_FILE), "not json").unwrap();
    let unreadable = result(root.path(), &record);
    assert_eq!(unreadable.state, TestState::Cancelled);
    assert!(unreadable.reason.is_some());
    let missing = load_result(root.path(), STAGE, &crate::host_verify::new_job_id());
    assert_eq!(missing.unwrap(), None);
}

#[test]
fn read_log_tail_is_bounded_and_ends_on_a_char_boundary() {
    let root = tempfile::tempdir().unwrap();
    let record = job(root.path(), JobState::Passed, None);
    let tail = |max| read_log_tail(root.path(), STAGE, &record.id, max).unwrap();
    assert_eq!(tail(10), "", "no log");
    let save = |bytes: &[u8]| save_job_file(root.path(), STAGE, &record.id, LOG_FILE, bytes);

    save("head €€€".as_bytes()).unwrap();
    assert_eq!(tail(9), "€€€");
    assert_eq!(tail(8), "€€", "a cut character is dropped");
    assert_eq!(tail(100), "head €€€");
    assert_eq!(tail(0), "");

    save(&[0xFF; 64]).unwrap();
    let invalid = tail(10);
    assert!(invalid.len() <= 10, "{} bytes", invalid.len());
}

#[test]
fn live_sees_a_queued_and_a_running_test_job_and_no_ended_one() {
    let root = tempfile::tempdir().unwrap();
    let work_dir = root.path();
    assert!(!live(work_dir, STAGE).unwrap(), "no jobs");
    let ended = [
        JobState::Passed,
        JobState::Failed,
        JobState::Cancelled,
        JobState::Interrupted,
    ];
    for state in ended {
        job(work_dir, state, None);
    }
    assert!(!live(work_dir, STAGE).unwrap());
    for state in [JobState::Queued, JobState::Running] {
        let record = job(work_dir, state, None);
        assert!(live(work_dir, STAGE).unwrap(), "{state:?}");
        assert!(!live(work_dir, OTHER_STAGE).unwrap());
        assert_eq!(cancel_live(work_dir, STAGE, "done").unwrap(), 1);
        assert!(load_record(work_dir, STAGE, &record.id).unwrap().is_some());
    }

    let damaged = job(work_dir, JobState::Passed, None);
    let dir = job_dir(work_dir, STAGE, &damaged.id).unwrap();
    std::fs::write(dir.join(RECORD_FILE), "not json").unwrap();
    assert!(live(work_dir, STAGE).is_err(), "unknown is no answer");
}

#[test]
fn cancel_live_ends_every_live_test_job_of_one_stage_and_no_other() {
    let root = tempfile::tempdir().unwrap();
    let work_dir = root.path();
    assert_eq!(cancel_live(work_dir, STAGE, "gone").unwrap(), 0);
    assert!(!work_dir.join(VERIFICATION_DIR).exists(), "nothing created");

    let mine = [JobState::Queued, JobState::Running].map(|state| job(work_dir, state, None));
    let ended = job(work_dir, JobState::Passed, None);
    let other = saved_job(
        work_dir,
        OTHER_STAGE,
        JobState::Running,
        None,
        TimeDelta::zero(),
    );
    let gate = running_record(STAGE, None);
    store::save_current(work_dir, &gate).unwrap();
    let damaged = job(work_dir, JobState::Running, None);
    let record_file = job_dir(work_dir, STAGE, &damaged.id).unwrap();
    std::fs::write(record_file.join(RECORD_FILE), "not json").unwrap();

    assert!(
        cancel_live(work_dir, STAGE, "gone").is_err(),
        "the damaged record is reported"
    );

    for before in mine {
        let after = load_record(work_dir, STAGE, &before.id).unwrap().unwrap();
        assert_eq!(after.state, JobState::Cancelled);
        assert_eq!(after.detail.as_deref(), Some("gone"));
        assert!(after.finished_at.is_some());
    }
    let unchanged = |record: &JobRecord| {
        load_record(work_dir, &record.stage_id, &record.id).unwrap() == Some(record.clone())
    };
    assert!(unchanged(&ended) && unchanged(&other));
    assert_eq!(store::load_current(work_dir, STAGE).unwrap(), Some(gate));
}

#[test]
#[serial]
fn retention_keeps_twenty_ended_jobs_and_every_live_one() {
    let fx = Fixture::new(StageType::Standard, 2);
    let old = |state, minutes| {
        saved_job(
            &fx.work_dir,
            STAGE,
            state,
            None,
            TimeDelta::minutes(minutes),
        )
    };
    let live = [old(JobState::Queued, 900), old(JobState::Running, 900)];
    let ended: Vec<_> = (0..23)
        .map(|index| old(JobState::Passed, 100 + index))
        .collect();
    let mut unanswered = old(JobState::Passed, 500);
    unanswered.requests = vec![crate::relay::new_request_id()];
    save_record(&fx.work_dir, &unanswered).unwrap();
    let claims = fx.work_dir.join(tests_rel(STAGE).unwrap()).join("claims");
    std::fs::create_dir(&claims).unwrap();
    let names = [(); 2].map(|()| claims.join(crate::relay::new_request_id()));
    for name in &names {
        std::fs::write(name, "job").unwrap();
    }
    let aged = std::time::SystemTime::now() - std::time::Duration::from_secs(25 * 60 * 60);
    let spent = std::fs::File::options().write(true).open(&names[0]);
    spent.unwrap().set_modified(aged).unwrap();

    submit(&fx.work_dir, &request("true")).unwrap();

    let left = job_ids(&fx.work_dir, STAGE).unwrap();
    let kept = |record: &JobRecord| left.contains(&record.id);
    assert!(live.iter().all(kept), "a live job is never removed");
    assert!(kept(&unanswered), "its caller has no answer yet");
    assert!(ended[..20].iter().all(kept), "the newest twenty stay");
    assert!(!ended[20..].iter().any(kept), "the older ones go");
    assert_eq!(left.len(), 2 + 20 + 1 + 1);
    assert!(!names[0].exists() && names[1].exists(), "a day-old claim");
}

#[test]
fn retention_never_removes_a_job_that_ended_within_thirty_minutes() {
    let root = tempfile::tempdir().unwrap();
    for _ in 0..25 {
        job(root.path(), JobState::Passed, None);
    }
    retention::prune(root.path(), STAGE).unwrap();
    assert_eq!(job_ids(root.path(), STAGE).unwrap().len(), 25);
}

fn file(argv: &[&str], dir: &str, timeout_secs: Option<u64>) -> RequestFile {
    RequestFile {
        argv: argv.iter().map(|word| word.to_string()).collect(),
        dir: dir.to_string(),
        timeout_secs,
    }
}

#[test]
fn check_request_refuses_nul_empty_and_oversized_words() {
    let long = "w".repeat(wire::MAX_WORD_BYTES + 1);
    let many = vec!["w"; wire::MAX_ARGV_WORDS + 1];
    let bad: [&[&str]; 5] = [&[], &["", "x"], &["a\0b"], &["a", &long], &many];
    for argv in bad {
        assert!(wire::check_request(&file(argv, "", None)).is_err());
    }
    assert_eq!(wire::check_request(&file(&["a", ""], "", None)), Ok(()));
    for dir in ["..", "a/../../b", "/etc", "a\0b"] {
        let refused = wire::check_request(&file(&["a"], dir, None));
        assert!(refused.is_err(), "{dir:?}");
    }
    assert_eq!(wire::check_request(&file(&["a"], "./b", None)), Ok(()));
    for (secs, accepted) in [(0, false), (1, true), (3600, true), (3601, false)] {
        let checked = wire::check_request(&file(&["a"], "", Some(secs)));
        assert_eq!(checked.is_ok(), accepted, "{secs}");
    }
}

#[test]
fn names_and_digests_tell_requests_apart() {
    let id = crate::relay::new_request_id();
    assert_eq!(
        wire::request_id_of(&wire::request_name(&id)),
        Some(id.as_str())
    );
    let upper = wire::request_name(&"A".repeat(32));
    for name in [
        wire::claimed_name(&id),
        upper,
        "../x.request.json".to_string(),
    ] {
        assert_eq!(wire::request_id_of(&name), None, "{name}");
    }
    let requests = [
        file(&["a", "b"], "", None),
        file(&["a b"], "", None),
        file(&["b"], "a", None),
        file(&["a", "b", ""], "", None),
        file(&["a", "b"], "", Some(300)),
    ];
    let digests: std::collections::HashSet<_> = requests.iter().map(wire::command_digest).collect();
    assert_eq!(digests.len(), requests.len());
    assert!(digests
        .iter()
        .all(|digest| store::validate_job_id(digest).is_ok()));
}

#[test]
fn a_refusal_line_is_bounded_and_holds_no_control_character() {
    let root = tempfile::tempdir().unwrap();
    let reason = format!("\x1b[2J\n{}", "\"".repeat(8 * 1024));
    record_refusal(root.path(), STAGE, Some("id"), &reason);
    let path = root.path().join(tests_rel(STAGE).unwrap());
    let text = std::fs::read_to_string(path.join("refusals.jsonl")).unwrap();
    assert!(text.len() <= 4 * 1024 + 1, "{} bytes", text.len());
    let line: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(line["request_id"], "id");
    let kept = line["reason"].as_str().unwrap();
    assert!(kept.starts_with("\\u{1b}[2J\\n"), "{kept}");
}

#[test]
fn open_request_dir_follows_no_link() {
    use std::os::unix::fs::symlink;

    let root = tempfile::tempdir().unwrap();
    let repo = root.path().canonicalize().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::create_dir(outside.path().join(TEST_REQUEST_DIR)).unwrap();
    let worktree = repo.join(".worktrees/s");
    std::fs::create_dir_all(&worktree).unwrap();
    let open = |worktree: &Path| open_request_dir(&repo, worktree);

    assert!(open(&worktree).unwrap().is_none(), "absent");
    symlink(
        outside.path().join(TEST_REQUEST_DIR),
        worktree.join(TEST_REQUEST_DIR),
    )
    .unwrap();
    assert!(open(&worktree).is_err(), "a linked request directory");
    std::fs::remove_file(worktree.join(TEST_REQUEST_DIR)).unwrap();
    std::fs::create_dir(worktree.join(TEST_REQUEST_DIR)).unwrap();
    assert!(open(&worktree).unwrap().is_some());
    let linked = repo.join(".worktrees/linked");
    symlink(outside.path(), &linked).unwrap();
    assert!(open(&linked).is_err(), "a linked worktree");
    assert!(open(outside.path()).is_err(), "outside the repository");
}

/// How `sh` ends when it runs the line built from `argv`.
fn shell_exit(argv: &[&str]) -> Option<i32> {
    let argv: Vec<String> = argv.iter().map(|word| word.to_string()).collect();
    std::process::Command::new("sh")
        .args(["-c", &wire::command_line(&argv)])
        .output()
        .unwrap()
        .status
        .code()
}

#[test]
fn a_first_word_is_never_read_as_an_assignment_or_a_reserved_word() {
    for word in [
        "FOO=bar",
        "_x1=",
        "PATH+=/nowhere",
        "if",
        "while",
        "done",
        "time",
    ] {
        let line = wire::command_line(&[word.to_string(), "true".to_string()]);
        assert_eq!(line, format!("'{word}' true"));
    }
    for word in ["FOO=bar", "if", "fi"] {
        assert_eq!(shell_exit(&[word]), Some(127), "{word}");
    }
    // Only the first word can be read as either; a plain one stays as written.
    for argv in [["env", "FOO=bar"], ["a/b=c", "if"], ["1=2", "done"]] {
        assert_eq!(wire::command_line(&argv.map(String::from)), argv.join(" "));
    }
}
