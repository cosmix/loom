//! Concurrency and check-slot tests for the host job child (`child::run_job`).
//!
//! Commands run unconfined (`command_confinement: inherit`), and markers live
//! in a `TempDir` outside the worktree so the tree digest never moves. Every
//! test on `Fixture` is serial because `Fixture` pins process-wide `HOME`.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serial_test::serial;
use tempfile::TempDir;

use super::run_job;
use crate::fs::stage_store::update_stage;
use crate::host_verify::slot_wait::load_slot_wait;
use crate::host_verify::tests_complete_support::{Fixture, STAGE};
use crate::host_verify::{JobKind, JobState};
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType};
use crate::verify::criteria::slots::Pool;

fn unconfined(stage_type: StageType, criteria: &[&str]) -> Fixture {
    let fx = Fixture::new(stage_type, 2);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage.acceptance = criteria
            .iter()
            .map(|command| AcceptanceCriterion::Simple((*command).to_string()))
            .collect();
        Ok(())
    })
    .expect("set unconfined criteria");
    fx
}

fn poll_until(what: &str, ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(30), "never: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wait_for_file_cmd(path: &Path) -> String {
    format!(
        "n=0; while [ ! -e '{}' ]; do n=$((n+1)); [ $n -le 300 ] || exit 1; sleep 0.05; done",
        path.display()
    )
}

#[test]
#[serial]
fn a_job_waits_for_a_slot_and_writes_its_wait() {
    let fx = unconfined(StageType::Standard, &["true"]);
    let record = fx.record(JobKind::Check, JobState::Running);
    let pool = Pool::new(&fx.work_dir, Arc::new(|| 4usize)).expect("open check-slot pool");

    let result = std::thread::scope(|scope| {
        let held = pool.all().expect("hold every slot");
        let work_dir = fx.work_dir.as_path();
        let job_id = record.id.as_str();
        let handle = scope.spawn(move || run_job(work_dir, STAGE, job_id).expect("run_job"));
        poll_until("job reports slot wait", || {
            load_slot_wait(work_dir, JobKind::Check, STAGE, job_id)
                .unwrap()
                .is_some_and(|wait| wait.waiting_since.is_some())
        });
        std::thread::sleep(Duration::from_millis(1_150));
        drop(held);
        handle.join().unwrap()
    });

    assert!(result.passed, "{result:?}");
    let wait = load_slot_wait(&fx.work_dir, JobKind::Check, STAGE, &record.id)
        .unwrap()
        .expect("slot-wait.json written");
    assert_eq!(wait.waiting_since, None, "{wait:?}");
    assert!(wait.waited_ms >= 1_000, "{wait:?}");
    let duration = result
        .criteria
        .iter()
        .find(|outcome| outcome.label == "acceptance-0")
        .and_then(|outcome| outcome.duration_ms)
        .expect("acceptance-0 duration");
    assert!(duration < 1_000, "wait must not charge command: {duration}");
}

#[test]
#[serial]
fn an_integration_verify_job_holds_every_slot() {
    let outside = TempDir::new().expect("marker dir");
    let up = outside.path().join("up");
    let go = outside.path().join("go");
    let command = format!("touch '{}'; {}", up.display(), wait_for_file_cmd(&go));
    let fx = unconfined(StageType::IntegrationVerify, &[&command]);
    let record = fx.record(JobKind::Check, JobState::Running);
    let pool = Pool::new(&fx.work_dir, Arc::new(|| 4usize)).expect("open check-slot pool");

    let result = std::thread::scope(|scope| {
        let work_dir = fx.work_dir.as_path();
        let job_id = record.id.as_str();
        let handle = scope.spawn(move || run_job(work_dir, STAGE, job_id).expect("run_job"));
        poll_until("criterion writes up marker", || up.exists());
        assert!(
            pool.try_one().expect("try_one").is_none(),
            "integration-verify job must hold every slot"
        );
        fs::write(&go, "").expect("write go marker");
        handle.join().unwrap()
    });

    assert!(result.passed, "{result:?}");
}

#[test]
#[serial]
fn a_job_without_a_pool_root_fails_and_runs_nothing() {
    let outside = TempDir::new().expect("marker dir");
    let ran = outside.path().join("ran");
    let command = format!("touch '{}'", ran.display());
    let fx = unconfined(StageType::Standard, &[&command]);
    let record = fx.record(JobKind::Check, JobState::Running);
    fs::write(fx.work_dir.join("check-slots"), "not a directory").expect("block pool root");

    let result = run_job(&fx.work_dir, STAGE, &record.id).expect("run_job saves error result");

    assert!(!result.passed, "{result:?}");
    assert!(result.error.is_some(), "expected pool error: {result:?}");
    assert!(result.criteria.is_empty(), "{result:?}");
    assert!(!ran.exists(), "no command may run without a check slot");
}
