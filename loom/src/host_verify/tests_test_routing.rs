use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use chrono::Utc;

use super::apply::{apply_finished, Applied};
use super::runner::{recover_after_restart, HostJobRunner, RunnerConfig};
use super::test_jobs::{self, TestRequest};
use super::tests_runner::{guarded_criterion, queue, running, state_root, STAGE};
use super::tests_runner_group::require_guardians;
use super::tests_runner_recovery::running_record;
use super::{child, child_watchdog, history, runner_records, store};
use super::{JobKind, JobRecord, JobResult, JobState};
use crate::test_stand_in::{require_signals, StandIn};

const SLEEP: &str = "exec sleep 30";
const PASS: &str = r#"printf '{"job_id":"%s","head":"","passed":true,"criteria":[],"error":null}' "$3" > "$LOOM_WORK_DIR/verification/$1/tests/$3/result.json""#;
const WATCHDOG_JOB: &str = "LOOM_HOST_TEST_ROUTING_WATCHDOG_JOB";

fn test_record(work: &Path, state: JobState) -> JobRecord {
    let record = JobRecord {
        kind: JobKind::Test,
        state,
        session_id: String::new(),
        head: String::new(),
        tree_digest: String::new(),
        cache: Default::default(),
        requests: Vec::new(),
        started_at: (state != JobState::Queued).then(Utc::now),
        finished_at: state.is_terminal().then(Utc::now),
        ..running_record(STAGE, None)
    };
    let request = TestRequest {
        stage_id: STAGE.to_string(),
        command: "true".to_string(),
        dir: ".".into(),
        timeout_secs: 60,
        tag: None,
        exclusive: false,
    };
    test_jobs::save_record(work, &record).unwrap();
    test_jobs::save_request(work, STAGE, &record.id, &request).unwrap();
    record
}

fn load_test_job(work: &Path, id: &str) -> JobRecord {
    test_jobs::load_record(work, STAGE, id).unwrap().unwrap()
}

fn test_dir(work: &Path, id: &str) -> PathBuf {
    store::stage_dir(work, STAGE)
        .unwrap()
        .join(test_jobs::TESTS_DIR)
        .join(id)
}

fn shell_runner(work: &Path, script: &str) -> anyhow::Result<HostJobRunner> {
    let mut config = RunnerConfig::daemon_default()?;
    config.program = "/bin/sh".into();
    config.args_prefix = vec!["-c".into(), script.into(), "sh".into()];
    Ok(HostJobRunner::new(work.to_path_buf(), config))
}

#[test]
fn a_queued_test_job_is_started_by_one_tick_and_never_named_by_a_slot() {
    require_guardians!("a_queued_test_job_is_started_by_one_tick_and_never_named_by_a_slot");
    let (_dir, work) = state_root();
    let test = test_record(&work, JobState::Queued);
    let mut runner = shell_runner(&work, SLEEP).unwrap();

    assert!(runner.tick().unwrap().is_empty());

    let record = load_test_job(&work, &test.id);
    assert!(running(&record), "{record:?}");
    let (_anchor, _criterion) = guarded_criterion(&work, &record);
    let stage = store::stage_dir(&work, STAGE).unwrap();
    assert!(!stage.join("current.json").exists());
    assert!(!stage.join("pending.json").exists());
    assert!(store::job_ids(&work, STAGE).unwrap().is_empty());
    let dir = test_dir(&work, &test.id);
    assert!(dir.join("child.log").is_file());
    assert!(dir.join("groups").is_file());
}

#[test]
fn a_gate_job_runs_beside_a_test_job_of_the_same_stage() {
    require_signals!();
    let (_dir, work) = state_root();
    let test = test_record(&work, JobState::Queued);
    let mut runner = shell_runner(&work, SLEEP).unwrap();
    runner.tick().unwrap();
    assert!(running(&load_test_job(&work, &test.id)));
    assert!(!runner.holds_stage(STAGE));

    let gate = queue(&work, STAGE, Utc::now());
    runner.tick().unwrap();

    let current = store::load_current(&work, STAGE).unwrap().unwrap();
    assert_eq!(current.id, gate.id);
    assert!(running(&current));
    assert!(runner.holds_stage(STAGE));
    assert!(running(&load_test_job(&work, &test.id)));
    assert!(runner.settle_held().is_empty());

    runner.shutdown();
    assert_eq!(load_test_job(&work, &test.id).state, JobState::Cancelled);
    let current = store::load_current(&work, STAGE).unwrap().unwrap();
    assert_eq!(current.state, JobState::Cancelled);
}

#[test]
fn a_test_job_is_settled_from_its_own_result() {
    require_signals!();
    let (_dir, work) = state_root();
    let test = test_record(&work, JobState::Queued);
    let mut runner = shell_runner(&work, PASS).unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Some(record) = runner.tick().unwrap().into_iter().next() {
            assert_eq!(record.id, test.id);
            assert_eq!(record.state, JobState::Passed, "{record:?}");
            assert_eq!(load_test_job(&work, &test.id), record);
            assert!(store::load_current(&work, STAGE).unwrap().is_none());
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("test job {} did not settle", test.id);
}

#[test]
fn a_running_test_job_is_interrupted_by_restart_recovery() {
    let (_dir, work) = state_root();
    let running = test_record(&work, JobState::Running);
    let queued = test_record(&work, JobState::Queued);

    let interrupted = recover_after_restart(&work).unwrap();

    assert_eq!(interrupted.len(), 1);
    let record = &interrupted[0];
    assert_eq!(record.id, running.id);
    assert_eq!(record.state, JobState::Interrupted);
    assert_eq!(
        record.detail.as_deref(),
        Some("daemon restarted during the run")
    );
    assert!(record.finished_at.is_some());
    assert_eq!(&load_test_job(&work, &running.id), record);
    assert_eq!(load_test_job(&work, &queued.id), queued);
}

#[test]
fn an_unheld_running_test_job_is_failed_like_a_gate_job() {
    let (_dir, work) = state_root();
    let test = test_record(&work, JobState::Running);
    let mut runner = shell_runner(&work, SLEEP).unwrap();

    let failed = runner.tick().unwrap();

    assert_eq!(failed.len(), 1);
    let record = &failed[0];
    assert_eq!(record.id, test.id);
    assert_eq!(record.state, JobState::Failed);
    assert_eq!(
        record.detail.as_deref(),
        Some(runner_records::NEVER_STARTED)
    );
    assert_eq!(&load_test_job(&work, &test.id), record);
}

#[test]
fn the_watchdog_does_not_stop_a_test_job_that_is_not_current() {
    if let Some(id) = std::env::var_os(WATCHDOG_JOB) {
        let work = PathBuf::from(std::env::var_os("LOOM_WORK_DIR").unwrap());
        let id = id.to_str().unwrap();
        assert_eq!(
            child::load_running(&work, STAGE, id).unwrap().kind,
            JobKind::Test
        );
        let _watchdog =
            child_watchdog::start(&work, STAGE, id).expect("owned child installs watchdog");
        std::thread::sleep(Duration::from_millis(250));
        fs::write(test_dir(&work, id).join("watchdog-survived"), b"").unwrap();
        return;
    }
    require_signals!();
    let (_dir, work) = state_root();
    let test = test_record(&work, JobState::Running);
    let gate = running_record(STAGE, None);
    store::save_current(&work, &gate).unwrap();
    let mut process = StandIn::group_leader(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "host_verify::tests_test_routing::the_watchdog_does_not_stop_a_test_job_that_is_not_current",
            ])
            .env(WATCHDOG_JOB, &test.id)
            .env("LOOM_WORK_DIR", &work),
    );

    let status = process.wait_within(Duration::from_secs(5));

    assert!(status.success(), "{status}");
    assert!(test_dir(&work, &test.id)
        .join("watchdog-survived")
        .is_file());
}

#[test]
fn apply_finished_ignores_a_test_job() {
    let (_dir, work) = state_root();
    let test = test_record(&work, JobState::Passed);
    let applied = apply_finished(&work, &test).unwrap();
    assert_eq!(
        applied,
        Applied::Ignored("a test job changes no stage".to_string())
    );
    assert!(test_dir(&work, &test.id).join("applied").is_file());
}

#[test]
fn a_test_job_writes_no_gate_history() {
    let (_dir, work) = state_root();
    let test = test_record(&work, JobState::Passed);
    history::record_ended(&work, &test).unwrap();
    assert!(!store::stage_dir(&work, STAGE)
        .unwrap()
        .join(history::HISTORY_FILE)
        .exists());
}

#[test]
fn a_removed_test_job_directory_is_never_recreated_as_a_gate_job() {
    let (_dir, work) = state_root();
    let test = test_record(&work, JobState::Passed);
    fs::remove_dir_all(test_dir(&work, &test.id)).unwrap();
    let result = JobResult {
        job_id: test.id.clone(),
        head: String::new(),
        passed: true,
        criteria: Vec::new(),
        error: None,
        policy_hash: None,
    };

    apply_finished(&work, &test).unwrap();
    store::save_record_result(&work, &test, &result).unwrap();

    assert!(store::job_ids(&work, STAGE).unwrap().is_empty());
    assert!(!test_dir(&work, &test.id).exists());
}

#[test]
fn job_rel_prefers_the_tests_directory_and_only_when_it_exists() {
    let (_dir, work) = state_root();
    let gate = running_record(STAGE, None);
    store::save_current(&work, &gate).unwrap();
    let gate_dir = store::stage_dir(&work, STAGE).unwrap().join(&gate.id);
    let test_dir = test_dir(&work, &gate.id);
    fs::create_dir(test_dir.parent().unwrap()).unwrap();

    assert_eq!(store::job_dir(&work, STAGE, &gate.id).unwrap(), gate_dir);
    fs::write(&test_dir, b"file").unwrap();
    assert_eq!(store::job_dir(&work, STAGE, &gate.id).unwrap(), gate_dir);
    fs::remove_file(&test_dir).unwrap();
    symlink(&gate_dir, &test_dir).unwrap();
    assert_eq!(store::job_dir(&work, STAGE, &gate.id).unwrap(), gate_dir);
    fs::remove_file(&test_dir).unwrap();
    fs::create_dir(&test_dir).unwrap();
    assert_eq!(store::job_dir(&work, STAGE, &gate.id).unwrap(), test_dir);
}
