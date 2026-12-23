//! The job child of a test job. The fixture pins `HOME`, so each test is serial. No nested
//! sandbox starts inside a gate, so the commands run under `inherit` with `allow_unconfined`.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use chrono::{Duration, Utc};
use serial_test::serial;

use super::*;
use crate::fs::safe_fs::MAX_LOG_BYTES;
use crate::fs::stage_store::update_stage;
use crate::host_verify::child::run_job;
use crate::host_verify::slot_wait::{save_slot_wait, SlotWait};
use crate::host_verify::tests_complete_support::{Fixture, STAGE};
use crate::host_verify::{new_job_id, JobKind, JobState};
use crate::models::stage::StageType;
use crate::relay::new_request_id;

fn inherit_fixture(setup: &[&str]) -> Fixture {
    let fx = Fixture::new(StageType::Standard, 2);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage.setup = setup.iter().map(|line| line.to_string()).collect();
        Ok(())
    })
    .expect("update the stage");
    fx
}

fn request(command: &str) -> TestRequest {
    TestRequest {
        stage_id: STAGE.to_string(),
        command: command.to_string(),
        dir: PathBuf::new(),
        timeout_secs: 60,
        tag: None,
        exclusive: false,
    }
}

/// Save a Running test job queued two seconds before it started.
fn save_running(fx: &Fixture, request: &TestRequest, requests: Vec<String>) -> JobRecord {
    let started = Utc::now();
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
        state: JobState::Running,
        requests,
        queued_at: started - Duration::seconds(2),
        started_at: Some(started),
        finished_at: None,
        pid: None,
        detail: None,
    };
    test_jobs::save_request(&fx.work_dir, STAGE, &record.id, request).expect("save the request");
    test_jobs::save_record(&fx.work_dir, &record).expect("save the record");
    record
}

/// The file the child saved; `load_result` answers `Running` until the record is settled.
fn saved(fx: &Fixture, record: &JobRecord) -> TestResult {
    let bytes =
        test_jobs::load_job_file(&fx.work_dir, STAGE, &record.id, test_jobs::RESULT_FILE).unwrap();
    serde_json::from_slice(&bytes.expect("the child saved a result")).expect("a TestResult")
}

fn run_saved(fx: &Fixture, record: &JobRecord) -> (JobResult, TestResult) {
    let result = run_job(&fx.work_dir, STAGE, &record.id).expect("run the job child");
    (result, saved(fx, record))
}

/// Run `request` as a host caller's job.
fn run_request(fx: &Fixture, request: &TestRequest) -> (JobResult, TestResult) {
    run_saved(fx, &save_running(fx, request, Vec::new()))
}

#[test]
#[serial]
fn the_streams_of_a_host_job_are_kept_apart() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);
    let record = save_running(&fx, &request("echo ok >&2"), Vec::new());
    run_saved(&fx, &record);
    let streams = test_jobs::load_streams(&fx.work_dir, STAGE, &record.id)
        .unwrap()
        .unwrap();
    assert_eq!(streams.stdout, "");
    assert!(streams.stderr.contains("ok"));
}

#[test]
#[serial]
fn an_early_line_is_kept() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);
    let record = save_running(
        &fx,
        &request("echo forbidden; yes line | head -n 200000"),
        Vec::new(),
    );
    run_saved(&fx, &record);
    let streams = test_jobs::load_streams(&fx.work_dir, STAGE, &record.id)
        .unwrap()
        .unwrap();
    assert!(streams.stdout.starts_with("forbidden\n"));
}

#[test]
#[serial]
fn a_workers_own_job_keeps_no_streams() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);
    let record = save_running(&fx, &request("echo ok"), vec![new_request_id()]);
    run_saved(&fx, &record);
    assert_eq!(
        test_jobs::load_streams(&fx.work_dir, STAGE, &record.id).unwrap(),
        None
    );
}

fn assert_cancelled(result: &JobResult, saved: &TestResult, reason: &str) {
    assert!(!result.passed);
    assert!(result.error.is_some(), "{result:?}");
    assert_eq!(saved.state, TestState::Cancelled);
    assert_eq!(saved.exit_code, None);
    let text = saved.reason.as_deref().expect("a reason");
    assert!(text.contains(reason), "{text}");
    assert!(text.len() <= REASON_MAX_BYTES && !text.contains('\n'));
}

#[test]
#[serial]
fn a_failing_command_is_exited_with_its_code_and_output() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);
    let command = "sh -c 'echo out; echo err >&2; exit 3'";
    let record = save_running(&fx, &request(command), Vec::new());
    let wait = SlotWait {
        waited_ms: 500,
        waiting_since: None,
    };
    save_slot_wait(&fx.work_dir, JobKind::Test, STAGE, &record.id, &wait).unwrap();

    let (result, saved) = run_saved(&fx, &record);

    assert_eq!((saved.state, saved.exit_code), (TestState::Exited, Some(3)));
    let shown = "    exit code: 3\n    stderr:\n      err\n    stdout:\n      out";
    assert_eq!(saved.output, shown);
    assert_eq!(saved.waited_ms, 2_500);
    assert_eq!(saved.started_at, record.started_at);
    let log = saved.log.expect("a log");
    assert!(log.is_absolute() && log.ends_with(test_jobs::LOG_FILE));
    let logged = fs::read_to_string(log).expect("read the log");
    assert_eq!(logged, "    stdout:\nout\n    stderr:\nerr\n");
    assert!(!result.passed && result.error.is_none(), "{result:?}");
    let outcome = &result.criteria[0];
    assert_eq!(outcome.log.as_deref(), Some(test_jobs::LOG_FILE));
    assert_eq!((outcome.label.as_str(), outcome.passed), ("test", false));
}

#[test]
#[serial]
fn a_passing_command_shows_its_output_without_any_of_its_own_lines() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);

    let (result, saved) = run_request(&fx, &request("printf 'a\nb'\necho end"));

    assert!(result.passed, "{result:?}");
    assert_eq!((saved.state, saved.exit_code), (TestState::Exited, Some(0)));
    let shown = "    exit code: 0\n    stdout:\n      a\n      bend";
    assert_eq!(saved.output, shown, "no line of the command is left");
}

#[test]
#[serial]
fn a_timed_out_command_is_timed_out() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);
    let slow = TestRequest {
        timeout_secs: 1,
        ..request("sleep 5")
    };

    let (result, saved) = run_request(&fx, &slow);

    assert_eq!((saved.state, saved.exit_code), (TestState::TimedOut, None));
    assert!(saved.duration_ms.is_some_and(|ms| ms >= 1_000));
    assert!(!result.passed);
}

#[test]
#[serial]
fn the_stage_setup_prefix_runs_first() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&["export MARK=${STAGE_ID}"]);

    let (_, ran) = run_request(&fx, &request("echo \"mark=$MARK\""));
    assert!(
        ran.output.contains(&format!("mark={STAGE}")),
        "{}",
        ran.output
    );

    let fx = inherit_fixture(&["exit 7"]);
    let (_, stopped) = run_request(&fx, &request("touch ran"));
    assert_eq!(stopped.exit_code, Some(7));
    assert!(
        !fx.worktree.join("ran").exists(),
        "a failed setup stops the command"
    );
}

#[test]
#[serial]
fn a_host_callers_context_variables_are_expanded() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);

    let (_, saved) = run_request(&fx, &request("echo 'id=${STAGE_ID}'"));

    let expected = format!("id={STAGE}");
    assert!(saved.output.contains(&expected), "{}", saved.output);
}

#[test]
#[serial]
fn a_directory_requests_words_stay_literal() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);
    let words = request("echo '${STAGE_ID}' '${WORKTREE}'");
    let record = save_running(&fx, &words, vec![new_request_id()]);

    let (_, saved) = run_saved(&fx, &record);

    let literal = "${STAGE_ID} ${WORKTREE}";
    assert!(saved.output.contains(literal), "{}", saved.output);
}

#[test]
#[serial]
fn a_job_whose_stage_became_unconfined_runs_nothing() {
    let fx = inherit_fixture(&["touch setup-ran"]);

    let (result, saved) = run_request(&fx, &request("touch command-ran"));

    assert_eq!(saved.state, TestState::Refused);
    assert!(saved
        .reason
        .is_some_and(|reason| reason == refusals::UNCONFINED_REASON));
    assert!(!result.passed);
    for marker in ["setup-ran", "command-ran"] {
        assert!(!fx.worktree.join(marker).exists(), "{marker}");
    }
}

#[test]
#[serial]
fn a_missing_worktree_is_cancelled_with_its_reason() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);
    fs::remove_dir_all(&fx.worktree).expect("remove the worktree");

    let (result, saved) = run_request(&fx, &request("true"));

    assert_cancelled(&result, &saved, "the tree of stage 'stage-a' is missing");
}

#[test]
#[serial]
fn a_working_directory_that_became_a_link_out_is_cancelled() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);
    let outside = fx.repo.join("outside");
    fs::create_dir(&outside).unwrap();
    symlink(&outside, fx.worktree.join("sub")).unwrap();
    let linked = TestRequest {
        dir: "sub".into(),
        ..request("touch ran")
    };

    let (result, saved) = run_request(&fx, &linked);

    assert_cancelled(
        &result,
        &saved,
        "working directory sub is outside the worktree",
    );
    assert!(!outside.join("ran").exists());
}

#[test]
#[serial]
fn the_log_is_capped_at_four_mib() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);

    let (_, saved) = run_request(&fx, &request("head -c 5000000 /dev/zero | tr '\\0' x"));

    let log = fs::read(saved.log.expect("a log")).expect("read the log");
    assert_eq!(log.len(), MAX_LOG_BYTES);
    assert!(log.ends_with(b"[truncated at 4 MiB]\n"));
    assert!(saved.output.len() <= SUMMARY_MAX_BYTES);
}

#[test]
#[serial]
fn a_sandbox_denial_is_named_without_a_dispute_command() {
    let _guard = refusals::allow_unconfined();
    let fx = inherit_fixture(&[]);

    let (_, saved) = run_request(&fx, &request("echo 'Error: kill EPERM' >&2; exit 1"));

    let output = &saved.output;
    assert!(output.contains("environment failure"), "{output}");
    assert!(output.contains("stderr:"), "the tail stays: {output}");
    assert!(!output.contains("dispute-criteria"), "{output}");
    assert!(!output.contains("criterion"), "{output}");
}
