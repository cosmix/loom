//! Frozen contracts of stage verification-skeleton: test jobs live apart from
//! the gate's two slots, the runner starts them and restart recovery ends
//! them, their slot wait is stored beside them, and a rerun by name that rests
//! on an unproven parser is marked in the history and counted.

use std::path::{Path, PathBuf};

use chrono::Utc;
use serde_json::json;
use tempfile::TempDir;

use super::history::{read, record_ended, GateRun};
use super::results::{save_run_facts, RunClass, RunFacts};
use super::runner::{recover_after_restart, HostJobRunner, RunnerConfig};
use super::slot_wait::{load_slot_wait, save_slot_wait, SlotWait, SLOT_WAIT_FILE};
use super::store::{self, save_current, save_result};
use super::test_jobs;
use super::tests_runner::{queue, running, state_root, STAGE};
use super::tests_runner_group::require_guardians;
use super::tests_runner_recovery::running_record;
use super::{CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use crate::fs::stage_store::create_stage;
use crate::models::stage::{Stage, StageStatus};
use crate::plan_stats::{finish_plan, read_current, GateStats};
use crate::testrun::{registry, UNPROVEN_RERUN_MARK};

/// A test job's record as `loom test` queues it.
fn test_record() -> JobRecord {
    JobRecord {
        kind: JobKind::Test,
        state: JobState::Queued,
        session_id: String::new(),
        head: String::new(),
        tree_digest: String::new(),
        requests: Vec::new(),
        started_at: None,
        ..running_record(STAGE, None)
    }
}

fn stage_state_dir(work: &Path) -> PathBuf {
    work.join("verification").join(STAGE)
}

/// Contract `a-queued-test-job-is-listed-and-leaves-the-slots-alone`.
#[test]
fn a_queued_test_job_is_listed_and_leaves_the_slots_alone() {
    let (_dir, work) = state_root();
    let record = test_record();

    test_jobs::save_record(&work, &record).unwrap();

    let queued = test_jobs::queued(&work).unwrap();
    assert_eq!(
        queued,
        vec![record.clone()],
        "queued must list exactly the saved test job"
    );
    let current = store::load_current(&work, STAGE).unwrap();
    assert!(
        current.is_none(),
        "a test job must not take the current slot: {current:?}"
    );
    let stage = stage_state_dir(&work);
    for slot in ["current.json", "pending.json"] {
        assert!(
            !stage.join(slot).exists(),
            "a test job must write no {slot}"
        );
    }
    let gate_jobs = store::job_ids(&work, STAGE).unwrap();
    assert!(
        gate_jobs.is_empty(),
        "a test job must have no 32-hex gate directory: {gate_jobs:?}"
    );
    let path = stage.join("tests").join(&record.id).join("record.json");
    assert!(path.is_file(), "expected the record at {}", path.display());
}

/// A runner whose children only sleep. The configuration comes from
/// `daemon_default`, so it names no job count.
fn sleeping_runner(work: &Path) -> HostJobRunner {
    let mut config = RunnerConfig::daemon_default().unwrap();
    config.program = "/bin/sh".into();
    config.args_prefix = vec!["-c".into(), "exec sleep 30".into(), "sh".into()];
    HostJobRunner::new(work.to_path_buf(), config)
}

/// Whether `pid` still names a process. A retired child is reaped, so it does not.
fn alive(pid: u32) -> bool {
    let pid = nix::unistd::Pid::from_raw(i32::try_from(pid).unwrap());
    nix::sys::signal::kill(pid, None).is_ok()
}

fn queue_test_job(work: &Path) -> JobRecord {
    let record = test_record();
    test_jobs::save_record(work, &record).unwrap();
    let request = json!({
        "stage_id": STAGE,
        "command": "true",
        "dir": ".",
        "timeout_secs": 60,
    });
    let request = serde_json::from_value(request).unwrap();
    test_jobs::save_request(work, STAGE, &record.id, &request).unwrap();
    record
}

fn load_test_job(work: &Path, job_id: &str) -> JobRecord {
    test_jobs::load_record(work, STAGE, job_id)
        .unwrap()
        .expect("the test job's record must exist")
}

/// Queue a gate check of the stage and tick it into a running child.
fn start_gate_job(runner: &mut HostJobRunner, work: &Path) -> JobRecord {
    queue(work, STAGE, Utc::now());
    runner.tick().unwrap();
    let gate = store::load_current(work, STAGE).unwrap().unwrap();
    assert!(running(&gate), "setup: the gate job must run: {gate:?}");
    gate
}

/// One tick starts the queued test job, a further tick leaves it running, and
/// the gate job runs on beside it. Returns the test job's running record.
fn start_and_keep(runner: &mut HostJobRunner, work: &Path, gate: &JobRecord) -> JobRecord {
    let queued = queue_test_job(work);
    runner.tick().unwrap();
    let started = load_test_job(work, &queued.id);
    assert!(
        running(&started),
        "one tick must make the test job Running with a pid: {started:?}"
    );

    let ended = runner.tick().unwrap();

    assert!(ended.is_empty(), "no job may end on this tick: {ended:?}");
    assert_eq!(
        load_test_job(work, &queued.id),
        started,
        "the test job must stay Running after a further tick"
    );
    assert!(
        alive(started.pid.unwrap()),
        "the test job's child must not be retired as not current"
    );
    let current = store::load_current(work, STAGE).unwrap();
    assert_eq!(
        current.as_ref(),
        Some(gate),
        "the gate job must be unchanged"
    );
    assert!(
        alive(gate.pid.unwrap()),
        "the gate job's child must still run"
    );
    started
}

/// Contract `a-queued-test-job-is-started-by-one-tick-and-a-restart-interrupts-it`.
#[test]
fn a_queued_test_job_is_started_by_one_tick_and_a_restart_interrupts_it() {
    require_guardians!("a_queued_test_job_is_started_by_one_tick_and_a_restart_interrupts_it");
    let (_dir, work) = state_root();
    let mut runner = sleeping_runner(&work);
    let gate = start_gate_job(&mut runner, &work);
    let started = start_and_keep(&mut runner, &work, &gate);
    // Saved after the last tick, so nothing has started it.
    let waiting = queue_test_job(&work);
    // The old daemon goes away: its children die, its records stay as they are.
    drop(runner);
    for pid in [gate.pid.unwrap(), started.pid.unwrap()] {
        assert!(!alive(pid), "no child may outlive its runner: {pid}");
    }

    let interrupted = recover_after_restart(&work).unwrap();

    let returned: Vec<JobState> = interrupted
        .iter()
        .filter(|record| record.id == started.id)
        .map(|record| record.state)
        .collect();
    assert_eq!(
        returned,
        vec![JobState::Interrupted],
        "recovery must return the running test job once, as Interrupted"
    );
    assert_eq!(
        load_test_job(&work, &started.id).state,
        JobState::Interrupted,
        "the test job must be Interrupted on disk"
    );
    assert_eq!(
        load_test_job(&work, &waiting.id),
        waiting,
        "a queued test job must be left alone"
    );
}

/// Saves a different wait for the job and reads it back.
fn round_trip(work: &Path, kind: JobKind, job_id: &str, wait: &SlotWait) {
    let before = load_slot_wait(work, kind, STAGE, job_id).unwrap();
    assert_eq!(before, None, "{kind:?}: no wait before one is saved");
    save_slot_wait(work, kind, STAGE, job_id, wait).unwrap();
    let after = load_slot_wait(work, kind, STAGE, job_id).unwrap();
    assert_eq!(after.as_ref(), Some(wait), "{kind:?}: the saved wait");
}

/// Contract `slot-wait-round-trips-for-gate-and-test-jobs`.
#[test]
fn slot_wait_round_trips_for_gate_and_test_jobs() {
    let (_dir, work) = state_root();
    let gate = running_record(STAGE, None);
    save_current(&work, &gate).unwrap();
    let test = test_record();
    test_jobs::save_record(&work, &test).unwrap();
    let gate_wait = SlotWait {
        waited_ms: 1500,
        ..Default::default()
    };
    let test_wait = SlotWait {
        waiting_since: Some(Utc::now()),
        ..Default::default()
    };

    round_trip(&work, JobKind::Check, &gate.id, &gate_wait);
    round_trip(&work, JobKind::Test, &test.id, &test_wait);

    let stage = stage_state_dir(&work);
    let tests = stage.join("tests");
    let gate_file = stage.join(&gate.id).join(SLOT_WAIT_FILE);
    let test_file = tests.join(&test.id).join(SLOT_WAIT_FILE);
    assert!(gate_file.is_file(), "expected {}", gate_file.display());
    assert!(test_file.is_file(), "expected {}", test_file.display());
    let strays = [
        stage.join(&test.id).join(SLOT_WAIT_FILE),
        tests.join(&gate.id).join(SLOT_WAIT_FILE),
    ];
    for stray in strays {
        assert!(!stray.exists(), "no wait expected at {}", stray.display());
    }
    for (kind, job_id, file) in [
        (JobKind::Check, &gate.id, gate_file),
        (JobKind::Test, &test.id, test_file),
    ] {
        std::fs::write(file, "not json").unwrap();
        let loaded = load_slot_wait(&work, kind, STAGE, job_id);
        assert!(loaded.is_err(), "{kind:?}: a corrupt file must be an error");
    }
}

/// Only the eight parsers never run against their runner are unproven.
fn only_the_eight_parsers_are_unproven() {
    let unproven = [
        "rspec",
        "gradle",
        "maven",
        "sbt",
        "phpunit",
        "pest",
        "swift-test",
        "mix-test",
    ];
    for name in unproven {
        let adapter = registry::by_name(name).unwrap_or_else(|| panic!("{name} is registered"));
        assert!(!adapter.failed_tests_proven(), "{name} must be unproven");
    }
    for adapter in registry::all() {
        let name = adapter.name();
        assert_eq!(
            adapter.failed_tests_proven(),
            !unproven.contains(&name),
            "{name}: proven unless it is one of the eight"
        );
    }
}

/// End a passed check whose one criterion reran two tests by name, and add it
/// to the stage's history.
fn record_rerun(work: &Path, unproven: bool, summary: &str) {
    let job = JobRecord {
        state: JobState::Passed,
        finished_at: Some(Utc::now()),
        ..running_record(STAGE, None)
    };
    save_current(work, &job).unwrap();
    let outcome = CriterionOutcome {
        label: "acceptance-0".to_string(),
        passed: true,
        summary: summary.to_string(),
        log: None,
        duration_ms: Some(10),
        origin: Some(RunOrigin::Ran),
    };
    let result = JobResult {
        job_id: job.id.clone(),
        head: job.head.clone(),
        passed: true,
        criteria: vec![outcome],
        error: None,
        policy_hash: None,
    };
    save_result(work, STAGE, &result).unwrap();
    let fact = json!({
        "label": "acceptance-0",
        "held_pass": false,
        "by_name": 2,
        "unproven": unproven,
    });
    let facts = RunFacts {
        class: RunClass::Continued,
        criteria: vec![serde_json::from_value(fact).unwrap()],
    };
    save_run_facts(work, STAGE, &job.id, &facts).unwrap();
    record_ended(work, &job).unwrap();
}

/// The history line takes the mark from the run fact, never from the summary.
fn the_history_takes_the_mark_from_the_fact(work: &Path) {
    record_rerun(work, true, "cargo test");
    record_rerun(work, false, &format!("cargo test\n{UNPROVEN_RERUN_MARK}"));

    let runs: Vec<GateRun> = read(work, STAGE).unwrap();

    let marks: Vec<bool> = runs
        .iter()
        .flat_map(|run| run.criteria.iter().map(|criterion| criterion.unproven))
        .collect();
    assert_eq!(
        marks,
        vec![true, false],
        "the first line is marked by its fact, the second only quotes the mark"
    );
}

/// The stage's gate statistics as the finished plan's record holds them.
fn finished_gate_stats(work: &Path) -> GateStats {
    let stage = Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        status: StageStatus::Completed,
        ..Stage::default()
    };
    create_stage(&stage, work).unwrap();
    let plan = "[plan]\nsource_path = \"doc/plans/IN_PROGRESS-PLAN-demo.md\"\n\
                plan_id = \"demo\"\nplan_name = \"Demo plan\"\nbase_branch = \"main\"\n";
    std::fs::write(work.join("config.toml"), plan).unwrap();
    let home = TempDir::new().unwrap();
    let _redirect = crate::user_config::redirect_user_config(home.path().join("config.toml"));
    finish_plan(work).unwrap();
    let record = read_current(work).expect("the finished plan has a current record");
    let stats = record.stages.into_iter().find(|s| s.id == STAGE);
    stats
        .and_then(|s| s.gates)
        .expect("the stage has gate statistics")
}

fn the_reruns_are_counted(work: &Path) {
    let gates = finished_gate_stats(work);
    assert_eq!(gates.reruns_by_name, 2, "both lines reran by name");
    assert_eq!(
        gates.reruns_unproven,
        Some(1),
        "one rerun rested on an unproven parser"
    );

    let mut json = serde_json::to_value(&gates).unwrap();
    let removed = json.as_object_mut().unwrap().remove("reruns_unproven");
    assert_eq!(removed, Some(json!(1)), "the counter is serialized");
    let older: GateStats = serde_json::from_str(&json.to_string()).unwrap();
    assert_eq!(
        older.reruns_unproven, None,
        "a record without the counter reads as not recorded, never zero"
    );
}

/// Contract `an-unproven-rerun-is-marked-in-the-history-and-counted`.
#[test]
fn an_unproven_rerun_is_marked_in_the_history_and_counted() {
    only_the_eight_parsers_are_unproven();
    let dir = TempDir::new().unwrap();
    let work = dir.path().join(".loom").join("work");
    std::fs::create_dir_all(&work).unwrap();
    the_history_takes_the_mark_from_the_fact(&work);
    the_reruns_are_counted(&work);
}
