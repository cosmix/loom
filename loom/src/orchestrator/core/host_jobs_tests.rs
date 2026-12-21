//! The host-job runner on the orchestrator tick: running, stopping, and
//! applying what ends, retries included.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use chrono::Utc;
use tempfile::TempDir;

use super::super::{Orchestrator, OrchestratorConfig};
use crate::fs::session_files::save_session;
use crate::host_verify::apply_retry::apply_record;
use crate::host_verify::history::{read, HISTORY_FILE};
use crate::host_verify::runner::{HostJobRunner, RunnerConfig};
use crate::host_verify::store::{
    load_current, load_job_file, save_current, save_job_file, save_result,
};
use crate::host_verify::submit::recorded::{
    last_full_check, note_gate_inputs, persist_recorded_answer, recorded_answer, remember_run,
};
use crate::host_verify::submit::{submit, Submission, SubmitRequest};
use crate::host_verify::{JobKind, JobRecord, JobResult, JobState};
use crate::models::session::{Session, SessionStatus};
use crate::models::stage::{Stage, StageStatus};
use crate::plan::ExecutionGraph;
use crate::test_stand_in::require_signals;
use crate::verify::contracts::refusal::{daemon_refusal, INFRASTRUCTURE_PREFIX};
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "stage-a";
/// Writes a passing `result.json` for the job the runner named.
const PASS: &str = r#"printf '{"job_id":"%s","head":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","passed":true,"criteria":[],"error":null}' "$3" > "$LOOM_WORK_DIR/verification/$1/$3/result.json""#;

/// An orchestrator over `<temp>/.loom/work`, with stage-a's file in place for
/// the runner.
fn orchestrator() -> (TempDir, PathBuf, Orchestrator) {
    let temp = TempDir::new().unwrap();
    let work = temp.path().join(".loom").join("work");
    std::fs::create_dir_all(&work).unwrap();
    let stage = Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        status: StageStatus::Executing,
        ..Stage::default()
    };
    crate::fs::stage_store::save_stage(&stage, &work).unwrap();
    let config = OrchestratorConfig {
        work_dir: work.clone(),
        repo_root: temp.path().to_path_buf(),
        enable_skill_routing: false,
        ..Default::default()
    };
    let graph = ExecutionGraph::build(Vec::new()).unwrap();
    let orchestrator = Orchestrator::new(config, graph).unwrap();
    (temp, work, orchestrator)
}

fn shell_runner(work: &Path, script: &str) -> HostJobRunner {
    let config = RunnerConfig {
        program: PathBuf::from("/bin/sh"),
        args_prefix: vec!["-c".into(), script.into(), "sh".into()],
        slots: 1,
    };
    HostJobRunner::new(work.to_path_buf(), config)
}

fn another_orchestrator(work: &Path, repo_root: &Path) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: work.to_path_buf(),
        repo_root: repo_root.to_path_buf(),
        enable_skill_routing: false,
        ..Default::default()
    };
    Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap()
}

fn queue(work: &Path, kind: JobKind) -> JobRecord {
    let request = SubmitRequest {
        stage_id: STAGE,
        session_id: "session-a",
        request_id: "r1",
        kind,
        head: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        tree_digest: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        cache: CachePolicy::Use,
        criteria: None,
    };
    match submit(work, &request, Utc::now()).unwrap() {
        Submission::Queued(record) => record,
        other => panic!("expected a queued job, got {other:?}"),
    }
}

/// Tick until the current record satisfies `done`, at most 20 s.
fn tick_until(
    orchestrator: &mut Orchestrator,
    work: &Path,
    done: impl Fn(&JobRecord) -> bool,
) -> JobRecord {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        orchestrator.tick_host_jobs();
        if let Some(record) = load_current(work, STAGE).unwrap().filter(&done) {
            return record;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the host job never reached the expected state");
}

#[test]
fn the_tick_runs_a_queued_job_to_its_result() {
    let (_temp, work, mut orchestrator) = orchestrator();
    orchestrator.set_host_job_runner(shell_runner(&work, PASS));
    let job = queue(&work, JobKind::Check);

    let ended = tick_until(&mut orchestrator, &work, |r| r.state.is_terminal());

    assert_eq!(ended.id, job.id);
    assert_eq!(ended.state, JobState::Passed, "{ended:?}");
}

/// The raw lines of the stage's history file: `read` keeps one run per job id and
/// would hide a second line for the same job.
fn history_lines(work: &Path) -> Vec<String> {
    let path = work.join("verification").join(STAGE).join(HISTORY_FILE);
    let text = std::fs::read_to_string(path).unwrap();
    text.lines().map(str::to_string).collect()
}

fn assert_one_history_line_for(work: &Path, job_id: &str) {
    let lines = history_lines(work);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let ids: Vec<String> = read(work, STAGE)
        .unwrap()
        .into_iter()
        .map(|run| run.job_id)
        .collect();
    assert_eq!(ids, [job_id]);
}

#[test]
fn the_tick_that_ends_a_job_records_one_gate_run() {
    let (_temp, work, mut orchestrator) = orchestrator();
    orchestrator.set_host_job_runner(shell_runner(&work, PASS));
    let job = queue(&work, JobKind::Check);

    tick_until(&mut orchestrator, &work, |r| r.state.is_terminal());
    orchestrator.tick_host_jobs();

    assert_one_history_line_for(&work, &job.id);
}

#[test]
fn stopping_a_running_check_records_one_gate_run() {
    require_signals!();
    let (_temp, work, mut orchestrator) = orchestrator();
    orchestrator.set_host_job_runner(shell_runner(&work, "sleep 600"));
    let job = queue(&work, JobKind::Check);
    tick_until(&mut orchestrator, &work, |r| {
        r.state == JobState::Running && r.pid.is_some()
    });

    orchestrator.stop_running_check(STAGE).unwrap();
    orchestrator.tick_host_jobs();

    assert_one_history_line_for(&work, &job.id);
}

#[test]
fn a_retried_application_records_no_second_gate_run() {
    let (_temp, work, mut orchestrator) = orchestrator();
    contract_writer(&work);
    // A failed completion cannot be applied while its session is unreadable.
    std::fs::write(work.join("sessions/session-a.md"), "not a session record").unwrap();
    orchestrator.set_host_job_runner(shell_runner(&work, "exit 1"));
    let job = queue(&work, JobKind::Complete);

    tick_until(&mut orchestrator, &work, |r| r.state.is_terminal());
    orchestrator.tick_host_jobs();
    orchestrator.tick_host_jobs();

    assert_eq!(marker(&work, &job), None, "the application keeps failing");
    assert_eq!(
        load_job_file(&work, STAGE, &job.id, "apply-attempts").unwrap(),
        Some(b"3".to_vec())
    );
    assert_eq!(history_lines(&work).len(), 1);
}

#[test]
fn a_gate_run_that_cannot_be_recorded_is_still_applied() {
    let (temp, work, mut orchestrator) = orchestrator();
    orchestrator.set_host_job_runner(shell_runner(&work, PASS));
    let job = queue(&work, JobKind::Check);
    let target = temp.path().join("target.jsonl");
    std::fs::write(&target, "").unwrap();
    let link = work.join("verification").join(STAGE).join(HISTORY_FILE);
    std::os::unix::fs::symlink(&target, link).unwrap();

    tick_until(&mut orchestrator, &work, |r| r.state.is_terminal());

    assert!(marker(&work, &job).is_some(), "the job is applied");
    assert_eq!(std::fs::read_to_string(target).unwrap(), "");
}

#[test]
fn stopping_the_host_jobs_cancels_a_running_job_and_kills_its_child() {
    require_signals!();
    let (_temp, work, mut orchestrator) = orchestrator();
    orchestrator.set_host_job_runner(shell_runner(&work, "sleep 600"));
    queue(&work, JobKind::Check);
    let running = tick_until(&mut orchestrator, &work, |r| {
        r.state == JobState::Running && r.pid.is_some()
    });

    orchestrator.stop_host_jobs();

    let stopped = load_current(&work, STAGE).unwrap().unwrap();
    assert_eq!(stopped.state, JobState::Cancelled);
    assert_eq!(stopped.detail.as_deref(), Some("daemon stopped"));
    let pid = nix::unistd::Pid::from_raw(i32::try_from(running.pid.unwrap()).unwrap());
    assert_eq!(
        nix::sys::signal::kill(pid, None),
        Err(nix::errno::Errno::ESRCH),
        "the stopped job's child must be killed and reaped"
    );
}

/// A freeze job that ends `Failed` records a refusal for stage-a's running
/// contract writer `session-a`; with the stage's contracts directory
/// read-only, every application of it fails. Returns the job's record once
/// the tick that ended it has run.
fn failing_freeze(work: &Path, orchestrator: &mut Orchestrator) -> JobRecord {
    let mut writer = Session::new_contract(STAGE);
    writer.id = "session-a".to_string();
    writer.status = SessionStatus::Running;
    save_session(&writer, work).unwrap();
    crate::fs::stage_store::update_stage(STAGE, work, |stage| {
        stage.session = Some(writer.id.clone());
        Ok(())
    })
    .unwrap();
    orchestrator.set_host_job_runner(shell_runner(work, "exit 1"));
    let contracts = contracts_dir(work);
    std::fs::create_dir_all(&contracts).unwrap();
    std::fs::set_permissions(&contracts, std::fs::Permissions::from_mode(0o555)).unwrap();
    queue(work, JobKind::Freeze);
    tick_until(orchestrator, work, |r| r.state.is_terminal())
}

fn contracts_dir(work: &Path) -> PathBuf {
    work.join("contracts").join(STAGE)
}

fn set_writable(work: &Path) {
    let contracts = contracts_dir(work);
    std::fs::set_permissions(&contracts, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn marker(work: &Path, job: &JobRecord) -> Option<String> {
    load_job_file(work, STAGE, &job.id, "applied")
        .unwrap()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

fn contract_writer(work: &Path) {
    let mut writer = Session::new_contract(STAGE);
    writer.id = "session-a".to_string();
    writer.status = SessionStatus::Running;
    save_session(&writer, work).unwrap();
    crate::fs::stage_store::update_stage(STAGE, work, |stage| {
        stage.session = Some(writer.id.clone());
        Ok(())
    })
    .unwrap();
}

fn terminal_freeze(work: &Path) -> JobRecord {
    contract_writer(work);
    let mut record = queue(work, JobKind::Freeze);
    record.state = JobState::Failed;
    record.finished_at = Some(Utc::now());
    save_current(work, &record).unwrap();
    record
}

#[test]
fn restart_applies_an_old_terminal_job_after_current_advances() {
    let (_temp, work, orchestrator) = orchestrator();
    let old = terminal_freeze(&work);
    let session_file = work.join("sessions/session-a.md");
    std::fs::write(&session_file, "not a session record").unwrap();
    apply_record(&work, &old);
    assert_eq!(marker(&work, &old), None);
    assert_eq!(
        load_job_file(&work, STAGE, &old.id, "apply-attempts").unwrap(),
        Some(b"1".to_vec())
    );
    contract_writer(&work);
    let current = queue(&work, JobKind::Check);

    orchestrator.report_host_job_recovery(Ok(Vec::new()));

    assert!(marker(&work, &old).is_some());
    assert_eq!(load_current(&work, STAGE).unwrap(), Some(current));
    let refusal = daemon_refusal(&work, STAGE).unwrap().unwrap();
    assert_eq!(refusal.session_id, "session-a");
    orchestrator.report_host_job_recovery(Ok(Vec::new()));
    assert_eq!(daemon_refusal(&work, STAGE).unwrap(), Some(refusal));
    assert_eq!(
        load_job_file(&work, STAGE, &old.id, "apply-attempts").unwrap(),
        Some(b"2".to_vec())
    );
}

#[test]
fn a_second_orchestrator_recovers_only_the_durable_unapplied_job() {
    let (temp, work, first) = orchestrator();
    let job = terminal_freeze(&work);
    std::fs::write(work.join("sessions/session-a.md"), "not a session record").unwrap();

    first.report_host_job_recovery(Ok(Vec::new()));
    assert_eq!(marker(&work, &job), None);
    assert_eq!(
        load_job_file(&work, STAGE, &job.id, "apply-attempts").unwrap(),
        Some(b"1".to_vec())
    );
    drop(first);

    contract_writer(&work);
    let second = another_orchestrator(&work, temp.path());
    second.report_host_job_recovery(Ok(Vec::new()));
    assert!(marker(&work, &job).is_some());
    assert_eq!(
        load_job_file(&work, STAGE, &job.id, "apply-attempts").unwrap(),
        Some(b"2".to_vec())
    );
}

#[test]
fn obsolete_freeze_binding_does_not_publish_a_refusal() {
    let (_temp, work, orchestrator) = orchestrator();
    let old = terminal_freeze(&work);
    crate::fs::stage_store::update_stage(STAGE, &work, |stage| {
        stage.session = Some("session-b".to_string());
        Ok(())
    })
    .unwrap();

    orchestrator.report_host_job_recovery(Ok(Vec::new()));

    assert!(marker(&work, &old).is_some());
    assert_eq!(daemon_refusal(&work, STAGE).unwrap(), None);
}

#[test]
fn newer_freeze_refusal_survives_an_older_retry_after_restart() {
    let (_temp, work, orchestrator) = orchestrator();
    let mut old = terminal_freeze(&work);
    old.detail = Some("older failure".to_string());
    save_current(&work, &old).unwrap();
    let mut new = queue(&work, JobKind::Freeze);
    new.state = JobState::Failed;
    new.finished_at = Some(Utc::now());
    new.detail = Some("newer failure".to_string());
    save_current(&work, &new).unwrap();
    queue(&work, JobKind::Check);

    orchestrator.report_host_job_recovery(Ok(Vec::new()));

    let refusal = daemon_refusal(&work, STAGE).unwrap().unwrap();
    assert_eq!(refusal.job_origin.unwrap().job_id, new.id);
    assert!(refusal
        .problems
        .iter()
        .any(|problem| problem.contains("newer failure")));
    assert!(marker(&work, &old).is_some());
    assert!(marker(&work, &new).is_some());
}

#[test]
fn exhausted_freeze_retry_publishes_an_infrastructure_refusal() {
    let (_temp, work, orchestrator) = orchestrator();
    let record = terminal_freeze(&work);
    save_job_file(&work, STAGE, &record.id, "apply-attempts", b"10").unwrap();

    orchestrator.report_host_job_recovery(Ok(Vec::new()));

    let note = marker(&work, &record).unwrap();
    assert!(
        note.starts_with("refused the contract run: infrastructure:"),
        "{note}"
    );
    let refusal = daemon_refusal(&work, STAGE).unwrap().unwrap();
    assert_eq!(refusal.session_id, "session-a");
    assert_eq!(refusal.job_origin.unwrap().job_id, record.id);
    assert!(refusal
        .problems
        .iter()
        .any(|problem| problem.starts_with(INFRASTRUCTURE_PREFIX)));
}

/// A root process writes through the read-only directory, so the failure
/// cannot be injected.
fn running_as_root() -> bool {
    // SAFETY: `geteuid` has no preconditions.
    unsafe { libc::geteuid() == 0 }
}

#[test]
fn an_application_that_fails_twice_is_applied_on_the_third_tick() {
    if running_as_root() {
        return;
    }
    let (_temp, work, mut orchestrator) = orchestrator();
    let job = failing_freeze(&work, &mut orchestrator);
    orchestrator.tick_host_jobs();
    assert_eq!(marker(&work, &job), None, "two failures leave it unmarked");
    assert_eq!(daemon_refusal(&work, STAGE).unwrap(), None);

    set_writable(&work);
    orchestrator.tick_host_jobs();

    assert!(
        marker(&work, &job).is_some(),
        "the third attempt applies it"
    );
    let stage = crate::fs::stage_store::load_stage(STAGE, &work).unwrap();
    assert_eq!(
        stage.status,
        StageStatus::Executing,
        "a refusal parks nothing"
    );
    let refusal = daemon_refusal(&work, STAGE)
        .unwrap()
        .expect("the refusal is recorded");
    assert_eq!(refusal.session_id, "session-a");
}

#[test]
fn an_application_that_fails_ten_times_is_marked_failed() {
    if running_as_root() {
        return;
    }
    let (_temp, work, mut orchestrator) = orchestrator();
    let job = failing_freeze(&work, &mut orchestrator);
    for _ in 0..8 {
        orchestrator.tick_host_jobs();
    }
    assert_eq!(marker(&work, &job), None, "nine failures leave it unmarked");

    orchestrator.tick_host_jobs();
    set_writable(&work);
    assert_eq!(marker(&work, &job), None, "refusal storage was unavailable");
    orchestrator.tick_host_jobs();

    let marked = marker(&work, &job).unwrap_or_default();
    assert!(marked.starts_with("refused the contract run:"), "{marked}");
    let stage = crate::fs::stage_store::load_stage(STAGE, &work).unwrap();
    assert_eq!(stage.status, StageStatus::Executing, "never applied again");
    assert!(daemon_refusal(&work, STAGE).unwrap().is_some());
}

#[test]
fn an_answered_job_reaches_the_gate_history_once() {
    let (_temp, work, mut orchestrator) = orchestrator();
    contract_writer(&work);
    std::fs::write(work.join("sessions/session-a.md"), "not a session record").unwrap();
    let now = Utc::now();
    let mut source = queue(&work, JobKind::Complete);
    note_gate_inputs(&work, &source);
    source.state = JobState::Failed;
    source.started_at = Some(now);
    source.finished_at = Some(now);
    save_current(&work, &source).unwrap();
    let result = JobResult {
        job_id: source.id.clone(),
        head: source.head.clone(),
        passed: false,
        criteria: Vec::new(),
        error: None,
        policy_hash: None,
    };
    save_result(&work, STAGE, &result).unwrap();
    remember_run(&work, &source).unwrap();
    save_job_file(&work, STAGE, &source.id, "applied", b"done").unwrap();

    let request = SubmitRequest {
        stage_id: STAGE,
        session_id: "session-a",
        request_id: "r2",
        kind: JobKind::Complete,
        head: &source.head,
        tree_digest: &source.tree_digest,
        cache: CachePolicy::Use,
        criteria: None,
    };
    let answer = recorded_answer(&work, &request, now).expect("source run answers request");
    persist_recorded_answer(&work, &answer).unwrap();
    save_current(&work, &answer.record).unwrap();

    orchestrator.tick_host_jobs();
    orchestrator.tick_host_jobs();

    assert_eq!(marker(&work, &answer.record), None, "stays unapplied");
    assert_one_history_line_for(&work, &answer.record.id);
    assert_eq!(
        load_job_file(&work, STAGE, &answer.record.id, "gate-run-recorded").unwrap(),
        Some(b"1".to_vec())
    );
}

#[test]
fn a_job_the_runner_ended_is_remembered_for_the_unchanged_tree() {
    let (_temp, work, mut orchestrator) = orchestrator();
    orchestrator.set_host_job_runner(shell_runner(&work, PASS));
    let job = queue(&work, JobKind::Check);
    note_gate_inputs(&work, &job);

    tick_until(&mut orchestrator, &work, |r| r.state.is_terminal());

    let remembered = last_full_check(&work, STAGE)
        .unwrap()
        .expect("ended gate job is remembered");
    assert_eq!(remembered.record.id, job.id);
    assert_eq!(remembered.record.state, JobState::Passed);
}
