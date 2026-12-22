//! When criteria run at the same time, and what stays in criterion order when
//! they do. Every wait inside a command is bounded, so a wrong order fails the
//! criterion instead of hanging the test.

use std::collections::BTreeSet;
use std::sync::{Arc, Barrier};
use std::time::{Duration, Instant};

use anyhow::bail;
use tempfile::TempDir;

use super::super::run_acceptance_with_config;
use super::*;
use crate::models::stage::{CommandConfinement, TruthCheck};
use crate::verify::criteria::slots::{enter_job_pool, JobPool, JobPoolGuard, Pool, SlotMode};
use crate::verify::criteria::{AcceptanceResult, CachePolicy, CriterionObserver, CriterionResult};

/// A checkout, a state root and the criterion indices the observer was told.
struct Run {
    checkout: TempDir,
    state_root: TempDir,
    seen: Arc<Mutex<Vec<usize>>>,
}

impl Run {
    fn new() -> Self {
        Self {
            checkout: TempDir::new().unwrap(),
            state_root: TempDir::new().unwrap(),
            seen: Arc::default(),
        }
    }

    fn pool(&self, ceiling: usize) -> Pool {
        Pool::new(self.state_root.path(), Arc::new(move || ceiling)).unwrap()
    }

    /// Put this thread in a host job.
    fn enter_job(&self, ceiling: usize, mode: SlotMode) -> JobPoolGuard {
        enter_job_pool(JobPool {
            pool: self.pool(ceiling),
            mode,
            on_wait: Arc::new(|_| {}),
        })
    }

    /// A configuration without the concurrency flag that records what the
    /// observer is told.
    fn config(&self) -> CriteriaConfig {
        let seen = Arc::clone(&self.seen);
        let observer = CriterionObserver(Arc::new(move |index: usize, _: &CriterionResult| {
            seen.lock().unwrap().push(index);
        }));
        CriteriaConfig::default()
            .with_cache_policy(CachePolicy::Bypass)
            .with_observer(observer)
    }

    fn accept(&self, stage: &Stage, config: &CriteriaConfig) -> AcceptanceResult {
        run_acceptance_with_config(stage, Some(self.checkout.path()), config).unwrap()
    }

    fn seen(&self) -> Vec<usize> {
        self.seen.lock().unwrap().clone()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.checkout.path().join(name)).unwrap()
    }
}

fn stage_of(stage_type: StageType, commands: &[&str]) -> Stage {
    let mut stage = Stage::new("concurrency".to_string(), None);
    stage.stage_type = stage_type;
    stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
    for command in commands {
        stage.add_acceptance_criterion(AcceptanceCriterion::Simple(command.to_string()));
    }
    stage
}

fn exclusive(command: &str) -> AcceptanceCriterion {
    AcceptanceCriterion::Extended(TruthCheck {
        command: command.to_string(),
        stdout_contains: Vec::new(),
        stdout_not_contains: Vec::new(),
        stderr_empty: None,
        exit_code: None,
        timeout_secs: None,
        description: None,
        exclusive: true,
    })
}

/// Shell text that waits about 15 s for the file `name`, then exits 1.
fn wait_for(name: &str) -> String {
    format!("n=0; while [ ! -e {name} ]; do n=$((n+1)); [ $n -le 300 ] || exit 1; sleep 0.05; done")
}

fn commands_of(result: &AcceptanceResult) -> Vec<&str> {
    let results = result.results().iter();
    results.map(|result| result.command.as_str()).collect()
}

#[test]
fn standard_criteria_overlap_and_notify_in_order() {
    let run = Run::new();
    let _job = run.enter_job(4, SlotMode::One);
    let ends_last = format!("touch up-0; {}; sleep 0.3", wait_for("up-1"));
    let ends_first = format!("touch up-1; {}", wait_for("up-0"));
    let stage = stage_of(StageType::Standard, &[&ends_last, &ends_first]);

    let result = run.accept(&stage, &run.config().with_concurrent_criteria());

    assert!(result.all_passed(), "each waits for the other: {result:?}");
    assert_eq!(run.seen(), [0, 1]);
    assert_eq!(commands_of(&result), [ends_last, ends_first]);
}

#[test]
fn only_selected_criteria_run_under_their_own_indices() {
    let run = Run::new();
    let _job = run.enter_job(4, SlotMode::One);
    let ends_last = format!("touch up-0; {}; sleep 0.3", wait_for("up-2"));
    let ends_first = format!("touch up-2; {}", wait_for("up-0"));
    let commands = [&ends_last, "touch ran-1", &ends_first];
    let stage = stage_of(StageType::Standard, &commands);
    let config = run.config().with_only(Some(BTreeSet::from([0, 2])));

    let result = run.accept(&stage, &config.with_concurrent_criteria());

    assert!(result.all_passed(), "{result:?}");
    assert_eq!(commands_of(&result), [ends_last, ends_first]);
    assert_eq!(run.seen(), [0, 2]);
    let ran_1 = run.checkout.path().join("ran-1");
    assert!(!ran_1.exists(), "criterion 1 ran");
}

/// Criterion 1 passes only when criterion 0 has ended before it starts.
fn assert_runs_one_after_another(run: &Run, stage_type: StageType, config: &CriteriaConfig) {
    let stage = stage_of(stage_type, &["sleep 0.5; touch ended-0", "test -e ended-0"]);
    let result = run.accept(&stage, config);
    assert!(result.all_passed(), "criterion 1 ran beside 0: {result:?}");
    assert_eq!(run.seen(), [0, 1]);
}

#[test]
fn outside_a_job_the_flag_runs_one_after_another() {
    let run = Run::new();
    let config = run.config().with_concurrent_criteria();
    assert_runs_one_after_another(&run, StageType::Standard, &config);
}

#[test]
fn without_the_flag_a_job_runs_one_after_another() {
    let run = Run::new();
    let _job = run.enter_job(4, SlotMode::One);
    assert_runs_one_after_another(&run, StageType::Standard, &run.config());
}

#[test]
fn integration_verify_criteria_run_one_after_another() {
    let run = Run::new();
    let _job = run.enter_job(4, SlotMode::All);
    let config = run.config().with_concurrent_criteria();
    assert_runs_one_after_another(&run, StageType::IntegrationVerify, &config);
}

#[test]
fn an_exclusive_criterion_runs_alone() {
    let run = Run::new();
    let _job = run.enter_job(4, SlotMode::One);
    std::fs::create_dir(run.checkout.path().join("running")).unwrap();
    let beside = [0, 1].map(|i| format!("touch running/{i}; sleep 1; rm running/{i}"));
    let mut stage = stage_of(StageType::Standard, &[&beside[0], &beside[1]]);
    stage.add_acceptance_criterion(exclusive(
        "sleep 0.3; ls running > early; sleep 0.3; ls running > late",
    ));

    let result = run.accept(&stage, &run.config().with_concurrent_criteria());

    assert!(result.all_passed(), "{result:?}");
    assert_eq!(run.seen(), [0, 1, 2]);
    for listing in ["early", "late"] {
        assert_eq!(run.read(listing), "", "{listing}: another criterion ran");
    }
}

#[test]
fn a_criterion_duration_excludes_its_slot_wait() {
    let run = Run::new();
    let _job = run.enter_job(1, SlotMode::One);
    let every = run.pool(1).all().unwrap();
    let stage = stage_of(StageType::Standard, &["true"]);
    let started = Instant::now();

    let result = std::thread::scope(|scope| {
        scope.spawn(move || {
            std::thread::sleep(Duration::from_secs(1));
            drop(every);
        });
        run.accept(&stage, &run.config())
    });

    let waited = started.elapsed() >= Duration::from_secs(1);
    assert!(waited, "the criterion must wait for the slot");
    assert!(result.all_passed(), "{result:?}");
    let duration = result.results()[0].duration;
    assert!(duration < Duration::from_secs(1), "{duration:?}");
}

/// Positions 0 to 2 run at once; 1 fails, then 0, and 2 ends after both.
#[test]
fn no_position_starts_after_an_error() {
    let all_started = Barrier::new(3);
    let zero_ends = Barrier::new(2);
    let started = Mutex::new(BTreeSet::new());
    let mut released = Vec::new();
    let pause = || std::thread::sleep(Duration::from_millis(200));
    let run = |position| {
        started.lock().unwrap().insert(position);
        if position > 2 {
            return Ok(position);
        }
        all_started.wait();
        if position == 1 {
            bail!("position 1");
        }
        if position == 0 {
            pause();
        }
        zero_ends.wait();
        if position == 0 {
            bail!("position 0");
        }
        pause();
        Ok(position)
    };

    let error = run_positions(3, 10, run, |position, item| released.push((position, item)));

    let error = error.unwrap_err().to_string();
    assert_eq!(error, "position 0", "the lowest position's error");
    assert_eq!(*started.lock().unwrap(), BTreeSet::from([0, 1, 2]));
    assert_eq!(released, [(2, 2)], "a started position is still released");
}

#[test]
fn in_order_releases_only_a_complete_prefix() {
    let mut order = InOrder::default();
    assert!(order.push(2, 'c').is_empty());
    assert_eq!(order.push(0, 'a'), ['a']);
    assert!(order.push(3, 'd').is_empty());
    assert_eq!(order.push(1, 'b'), ['b', 'c', 'd']);
    assert_eq!(order.push(4, 'e'), ['e']);
}
