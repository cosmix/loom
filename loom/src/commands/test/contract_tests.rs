//! Contracts of what `loom test` prints and returns, from the job child's run
//! to the rendered answer. The fixture pins `HOME`, so each test that builds
//! one is serial. Commands run unconfined under the guard of
//! `allow_unconfined`, because no nested sandbox starts inside a gate.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::Utc;
use serial_test::serial;

use super::report::render;
use super::request::write_request;
use super::wait::{await_answer, Answer};
use crate::fs::stage_store::update_stage;
use crate::git::worktree::TEST_REQUEST_DIR;
use crate::host_verify::child::run_job;
use crate::host_verify::test_jobs::drain::drain_request_dirs;
use crate::host_verify::test_jobs::publish::publish_ended;
use crate::host_verify::test_jobs::refusals::allow_unconfined;
use crate::host_verify::test_jobs::wire::RequestFile;
use crate::host_verify::test_jobs::{
    load_result, queued, save_record, save_request, TestRequest, TestResult, TestState,
};
use crate::host_verify::tests_complete_support::{Fixture, STAGE};
use crate::host_verify::{new_job_id, JobKind, JobRecord, JobState};
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType};
use crate::process::is_process_alive;
use crate::relay::new_request_id;
use crate::verify::criteria::CachePolicy;

const FAILING: &str = "sh -c 'echo out-line; echo err-line >&2; exit 3'";

/// A standard stage whose commands run unconfined, with a setup command.
fn inherit_fixture() -> Fixture {
    let fx = Fixture::new(StageType::Standard, 2);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage.setup = vec!["echo setup-line".to_string()];
        stage.acceptance = vec![AcceptanceCriterion::Simple(FAILING.to_string())];
        Ok(())
    })
    .expect("update the stage");
    fx
}

/// A Running test job of the request `id`, as the queue and the runner leave it.
fn running_job(fx: &Fixture, id: &str, command: &str, timeout_secs: u64) -> JobRecord {
    let now = Utc::now();
    let record = JobRecord {
        id: new_job_id(),
        submission_order: 0,
        stage_id: STAGE.to_string(),
        session_id: String::new(),
        kind: JobKind::Test,
        head: String::new(),
        tree_digest: String::new(),
        cache: CachePolicy::default(),
        criteria: None,
        contracts: false,
        at_base: false,
        state: JobState::Running,
        requests: vec![id.to_string()],
        queued_at: now,
        started_at: Some(now),
        finished_at: None,
        pid: None,
        detail: None,
    };
    let request = TestRequest {
        stage_id: STAGE.to_string(),
        command: command.to_string(),
        dir: PathBuf::new(),
        timeout_secs,
        tag: None,
        exclusive: false,
    };
    save_request(&fx.work_dir, STAGE, &record.id, &request).expect("save the request");
    save_record(&fx.work_dir, &record).expect("save the record");
    record
}

/// Run the job child in this process and settle the record as the runner would.
fn run_and_settle(fx: &Fixture, mut record: JobRecord) {
    let result = run_job(&fx.work_dir, STAGE, &record.id).expect("run the job child");
    record.state = if result.passed {
        JobState::Passed
    } else {
        JobState::Failed
    };
    record.finished_at = Some(Utc::now());
    save_record(&fx.work_dir, &record).expect("settle the record");
}

/// Publish the ended job of request `id` and read it as `loom test` does.
fn published_answer(fx: &Fixture, id: &str) -> (String, i32) {
    let published = publish_ended(&fx.work_dir, &fx.repo, &[STAGE.to_string()]);
    assert_eq!(published, 1, "one ended job is published");
    render(&await_answer(&fx.worktree, id, Duration::from_secs(10)))
}

fn make_request_dir(fx: &Fixture) {
    fs::create_dir_all(fx.worktree.join(TEST_REQUEST_DIR)).expect("create the request directory");
}

/// The gate's own rendering of `FAILING`: the summary of a check job's outcome.
fn gate_summary(fx: &Fixture) -> String {
    let record = fx.record(JobKind::Check, JobState::Running);
    let result = run_job(&fx.work_dir, STAGE, &record.id).expect("run the check");
    let outcome = result.criteria.iter().find(|c| c.label == "acceptance-0");
    outcome.expect("the criterion ran").summary.clone()
}

/// The lines after the first, less the ones only a test job's report has.
fn body(text: &str) -> Vec<&str> {
    const OWN_LINES: [&str; 3] = ["Waited ", "Full log: ", "Log: "];
    text.lines()
        .skip(1)
        .filter(|line| !OWN_LINES.iter().any(|own| line.starts_with(own)))
        .collect()
}

/// From the written request to the printed answer, with nothing in between
/// written here but the record's state, which is the runner's to change.
fn assert_the_whole_way_reads_the_same() {
    let fx = inherit_fixture();
    let words = ["sh", "-c", "echo out-line; exit 3"];
    let file = RequestFile {
        argv: words.map(str::to_string).to_vec(),
        dir: String::new(),
        timeout_secs: None,
    };
    let id = write_request(&fx.worktree, &file).expect("write the request");
    let stages = [STAGE.to_string()];
    let report = drain_request_dirs(&fx.work_dir, &fx.repo, &stages, &|_| Ok(true));
    assert_eq!(report.claimed, 1);
    let mut jobs = queued(&fx.work_dir).expect("list the queued test jobs");
    let mut record = jobs.pop().expect("a queued test job");
    assert!(jobs.is_empty(), "one request, one job");
    record.state = JobState::Running;
    record.started_at = Some(Utc::now());
    save_record(&fx.work_dir, &record).expect("start the job");

    run_and_settle(&fx, record);

    let (text, code) = published_answer(&fx, &id);
    assert_eq!(text.lines().next(), Some("Test job: exited 3"));
    assert_eq!(code, 3);
    assert!(text.contains("out-line"), "{text}");
}

#[test]
#[serial]
fn a_test_job_reads_as_the_gate_records_it() {
    let _guard = allow_unconfined();
    let fx = inherit_fixture();
    let summary = gate_summary(&fx);
    for expected in ["out-line", "err-line", "setup-line", "exit code: 3"] {
        assert!(summary.contains(expected), "the gate's text: {summary}");
    }
    make_request_dir(&fx);
    let id = new_request_id();
    let record = running_job(&fx, &id, FAILING, 120);
    let job = record.id.clone();

    run_and_settle(&fx, record);

    let (text, code) = published_answer(&fx, &id);
    assert_eq!(text.lines().next(), Some("Test job: exited 3"));
    assert_eq!(code, 3);
    assert_eq!(body(&text), body(&summary), "the gate's own rendering");
    let result = load_result(&fx.work_dir, STAGE, &job).expect("load the result");
    let result = result.expect("the job has a result");
    assert_eq!(
        (result.state, result.exit_code),
        (TestState::Exited, Some(3))
    );

    assert_the_whole_way_reads_the_same();
}

/// Whether the process `pid` ends within five seconds.
fn ends_soon(pid: u32) -> bool {
    let deadline = Instant::now() + Duration::from_secs(5);
    while is_process_alive(pid) {
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    true
}

#[test]
#[serial]
fn a_command_past_its_timeout_is_killed_and_reads_124() {
    let _guard = allow_unconfined();
    let fx = inherit_fixture();
    make_request_dir(&fx);
    let pid_file = fx.repo.join("sleeper.pid");
    let path = pid_file.display();
    let command = format!("sh -c 'sleep 60 & echo $! > \"{path}\"; wait'");
    let id = new_request_id();
    let record = running_job(&fx, &id, &command, 1);
    let job = record.id.clone();

    let started = Instant::now();
    run_and_settle(&fx, record);
    assert!(started.elapsed() < Duration::from_secs(30), "it was killed");

    let result = load_result(&fx.work_dir, STAGE, &job).expect("load the result");
    let result = result.expect("the job has a result");
    assert_eq!(
        (result.state, result.exit_code),
        (TestState::TimedOut, None)
    );
    let (text, code) = published_answer(&fx, &id);
    let first = text.lines().next().unwrap_or_default();
    assert!(first.starts_with("Test job: timed out after"), "{text}");
    assert_eq!(code, 124);
    let pid = fs::read_to_string(&pid_file).expect("the command wrote its child's id");
    let pid = pid.trim().parse().expect("a process id");
    assert!(ends_soon(pid), "the command's child {pid} outlived it");
}

fn ended(state: TestState, exit_code: Option<i32>, reason: Option<&str>) -> Answer {
    let result = TestResult {
        state,
        exit_code,
        started_at: Some(Utc::now()),
        finished_at: Some(Utc::now()),
        duration_ms: Some(1000),
        waited_ms: 0,
        output: String::new(),
        log: None,
        reason: reason.map(str::to_string),
    };
    Answer::Ended {
        id: new_request_id(),
        result,
        requested_at: None,
        log: None,
    }
}

#[test]
fn the_first_line_and_the_exit_code_agree_for_every_ending() {
    let first_line = |answer: &Answer| {
        let (text, code) = render(answer);
        (text.lines().next().unwrap_or_default().to_string(), code)
    };
    for code in [0, 3, 124, 125, 75] {
        let answer = ended(TestState::Exited, Some(code), None);
        let expected = (format!("Test job: exited {code}"), code);
        assert_eq!(first_line(&answer), expected);
    }
    let pending = Answer::Pending {
        id: new_request_id(),
        note: None,
    };
    let cases = [
        (
            ended(TestState::TimedOut, None, None),
            "Test job: timed out after",
            124,
        ),
        (
            ended(TestState::Refused, None, Some("no such directory")),
            "Test job: refused: no such directory",
            125,
        ),
        (
            ended(TestState::Cancelled, None, Some("agents taken down")),
            "Test job: cancelled: agents taken down",
            125,
        ),
        (pending, "Test job: pending (", 75),
    ];
    for (answer, start, expected) in cases {
        let (line, code) = first_line(&answer);
        assert!(line.starts_with(start), "{line}");
        assert_eq!(code, expected, "{line}");
    }
}
