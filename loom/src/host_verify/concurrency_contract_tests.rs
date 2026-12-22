//! Frozen contracts of stage check-concurrency for the host job: a standard
//! stage's criteria run at the same time under the project's ceiling, an
//! integration-verify or exclusive command holds every check slot, a wait for
//! a slot is reported and charged to nothing, and a rerun by name that rests on
//! an unproven parser says so in the report.
//!
//! The stages' commands run unconfined (`command_confinement: inherit`). Every
//! marker they write lies in a directory outside the checkout, because a file
//! in the worktree moves the tree digest. Every test on a `Fixture` is serial:
//! the fixture pins `HOME`, which is process-wide. A wait inside a command ends
//! after about 15 s, so a wrong implementation fails instead of hanging.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use serial_test::serial;
use tempfile::TempDir;

use super::child::{run_job, slot_mode, SUMMARY_MAX_BYTES};
use super::child_progress::Progress;
use super::child_results::{record_by_name, rerun_note};
use super::results::{save_run_facts, CriterionFact, Rerun, RunClass, RunFacts};
use super::runner::HostJobRunner;
use super::slot_wait::{load_slot_wait, save_slot_wait, SlotWait};
use super::tests_complete_support::{Fixture, SESSION, STAGE};
use super::tests_runner::{queue, running, shell, state_root, tick_until, PASS};
use super::tests_runner_recovery::running_record;
use super::wait::{WaitOutcome, WaitSite};
use super::{
    history, store, test_jobs, wait_report, CriterionOutcome, JobKind, JobRecord, JobResult,
    JobState,
};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType, TruthCheck};
use crate::testrun::{registry, UNPROVEN_RERUN_MARK};
use crate::user_config::ceilings::check_commands_in_force;
use crate::user_config::redirect_user_config;
use crate::verify::criteria::slots::{Pool, SlotMode};
use crate::verify::criteria::{CachePolicy, CriterionResult};

/// A directory outside every checkout for what the commands write.
struct Marks {
    dir: TempDir,
}

impl Marks {
    fn new() -> Self {
        let dir = TempDir::new().expect("marker dir");
        Self { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// `name`'s path quoted for a shell command.
    fn sh(&self, name: &str) -> String {
        format!("'{}'", self.path(name).display())
    }

    fn mkdir(&self, name: &str) {
        fs::create_dir(self.path(name)).expect("create a marker directory");
    }

    fn write(&self, name: &str) {
        fs::write(self.path(name), "").expect("write a marker");
    }

    /// Shell text that waits for `name`, at most 300 times 0.05 s, and exits 1
    /// when it never appears.
    fn wait(&self, name: &str) -> String {
        format!(
            "n=0; while [ ! -e {} ]; do n=$((n+1)); [ $n -le 300 ] || exit 1; sleep 0.05; done",
            self.sh(name)
        )
    }
}

fn simple(command: String) -> AcceptanceCriterion {
    AcceptanceCriterion::Simple(command)
}

fn extended(command: String, timeout_secs: Option<u64>, exclusive: bool) -> AcceptanceCriterion {
    AcceptanceCriterion::Extended(TruthCheck {
        command,
        stdout_contains: Vec::new(),
        stdout_not_contains: Vec::new(),
        stderr_empty: None,
        exit_code: None,
        timeout_secs,
        description: None,
        exclusive,
    })
}

/// A version 2 stage of `stage_type` with the unconfined `criteria`.
fn unconfined(stage_type: StageType, criteria: Vec<AcceptanceCriterion>) -> Fixture {
    let fx = Fixture::new(stage_type, 2);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage.acceptance = criteria;
        Ok(())
    })
    .expect("set the acceptance criteria");
    fx
}

fn run_check(work_dir: &Path, record: &JobRecord) -> JobResult {
    run_job(work_dir, STAGE, &record.id).expect("run_job")
}

/// The project's pool as another process sees it, at a ceiling of 4.
fn pool(work_dir: &Path) -> Pool {
    Pool::new(work_dir, Arc::new(|| 4usize)).expect("open the project's check slots")
}

/// Whether another process could start a check command now.
fn slot_free(pool: &Pool) -> bool {
    pool.try_one().expect("try a check slot").is_some()
}

/// Poll until `done`, at most 30 s.
fn until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(30), "never: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The labels of the acceptance outcomes, in their recorded order.
fn acceptance_labels(outcomes: &[CriterionOutcome]) -> Vec<&str> {
    outcomes
        .iter()
        .map(|outcome| outcome.label.as_str())
        .filter(|label| label.starts_with("acceptance-"))
        .collect()
}

/// Contract `standard-criteria-overlap-and-report-in-criterion-order`.
#[test]
#[serial]
fn standard_criteria_overlap_and_report_in_criterion_order() {
    let marks = Marks::new();
    let slow = format!(
        "touch {}; {}; sleep 0.5",
        marks.sh("up-0"),
        marks.wait("up-1")
    );
    let quick = format!("touch {}; {}", marks.sh("up-1"), marks.wait("up-0"));
    let fx = unconfined(StageType::Standard, vec![simple(slow), simple(quick)]);
    let record = fx.record(JobKind::Check, JobState::Running);

    let result = run_check(&fx.work_dir, &record);

    assert!(
        result.passed,
        "each criterion waits for the other: {result:?}"
    );
    let expected = ["acceptance-0", "acceptance-1"];
    assert_eq!(acceptance_labels(&result.criteria), expected, "{result:?}");
    let progress = store::read_progress(&fx.work_dir, STAGE, &record.id).unwrap();
    assert_eq!(
        acceptance_labels(&progress),
        expected,
        "progress.jsonl must hold the outcomes in criterion order"
    );
}

/// Contract `integration-verify-criteria-run-alone-on-every-slot`.
#[test]
#[serial]
fn integration_verify_criteria_run_alone_on_every_slot() {
    let marks = Marks::new();
    let lock = marks.sh("lock");
    let criteria = (0..2)
        .map(|i| {
            let up = marks.sh(&format!("up-{i}"));
            let go = marks.wait(&format!("go-{i}"));
            simple(format!(
                "mkdir {lock} || exit 1; touch {up}; {go}; rmdir {lock}"
            ))
        })
        .collect();
    let fx = unconfined(StageType::IntegrationVerify, criteria);
    let record = fx.record(JobKind::Check, JobState::Running);
    let work_dir = fx.work_dir.as_path();
    let other = pool(work_dir);

    let result = std::thread::scope(|scope| {
        let job = scope.spawn(|| run_check(work_dir, &record));
        for i in 0..2 {
            let up = marks.path(&format!("up-{i}"));
            until("the criterion is up", || up.exists());
            assert!(
                !slot_free(&other),
                "criterion {i} must hold every slot while it runs"
            );
            marks.write(&format!("go-{i}"));
        }
        job.join().unwrap()
    });

    assert!(result.passed, "no two criteria may run at once: {result:?}");
    assert_eq!(
        acceptance_labels(&result.criteria),
        ["acceptance-0", "acceptance-1"]
    );
}

/// Contract `an-exclusive-criterion-runs-alone`.
#[test]
#[serial]
fn an_exclusive_criterion_runs_alone() {
    let marks = Marks::new();
    marks.mkdir("running");
    let mut criteria: Vec<AcceptanceCriterion> = (0..2)
        .map(|i| {
            let own = marks.sh(&format!("running/{i}"));
            simple(format!("touch {own}; sleep 1; rm {own}"))
        })
        .collect();
    let running_dir = marks.sh("running");
    let alone = format!(
        "sleep 0.3; ls {running_dir} > {}; sleep 0.3; ls {running_dir} > {}",
        marks.sh("early"),
        marks.sh("late")
    );
    criteria.push(extended(alone, None, true));
    let fx = unconfined(StageType::Standard, criteria);
    let record = fx.record(JobKind::Check, JobState::Running);

    let result = run_check(&fx.work_dir, &record);

    assert!(result.passed, "{result:?}");
    assert_eq!(
        acceptance_labels(&result.criteria),
        ["acceptance-0", "acceptance-1", "acceptance-2"]
    );
    for listing in ["early", "late"] {
        let seen = fs::read_to_string(marks.path(listing)).expect("the criterion's listing");
        assert_eq!(seen, "", "{listing}: another criterion ran beside it");
    }
}

/// Run the job of `record` while the test holds every slot, and release them
/// 1.5 s after the job reported that it waits.
fn run_behind_a_held_pool(work_dir: &Path, record: &JobRecord) -> JobResult {
    let other = pool(work_dir);
    let waits = || {
        load_slot_wait(work_dir, JobKind::Check, STAGE, &record.id)
            .unwrap()
            .is_some_and(|wait| wait.waiting_since.is_some())
    };
    std::thread::scope(|scope| {
        // Local to the closure, so a failed assertion releases the job.
        let held = other.all().expect("hold every slot");
        let job = scope.spawn(|| run_check(work_dir, record));
        until("the job reports its wait", waits);
        std::thread::sleep(Duration::from_millis(1_500));
        assert!(waits(), "the job must still wait for the held slots");
        drop(held);
        job.join().unwrap()
    })
}

/// Contract `a-job-that-waited-for-slots-reports-the-wait`.
#[test]
#[serial]
fn a_job_that_waited_for_slots_reports_the_wait() {
    // The wait is longer than the command's timeout.
    let criterion = extended("true".to_string(), Some(1), false);
    let fx = unconfined(StageType::Standard, vec![criterion]);
    let record = fx.record(JobKind::Check, JobState::Running);

    let result = run_behind_a_held_pool(&fx.work_dir, &record);

    assert!(result.passed, "{result:?}");
    let wait = load_slot_wait(&fx.work_dir, JobKind::Check, STAGE, &record.id)
        .unwrap()
        .expect("the job wrote its slot wait");
    assert_eq!(wait.waiting_since, None, "nothing waits any more: {wait:?}");
    assert!(wait.waited_ms >= 1_000, "{wait:?}");
    let duration = result
        .criteria
        .iter()
        .find(|outcome| outcome.label == "acceptance-0")
        .and_then(|outcome| outcome.duration_ms)
        .expect("acceptance-0 has a duration");
    assert!(
        duration < 1_000,
        "the wait is no part of the command's {duration} ms"
    );

    let ended = JobRecord {
        state: JobState::Passed,
        started_at: Some(record.queued_at),
        finished_at: Some(Utc::now()),
        ..record
    };
    history::record_ended(&fx.work_dir, &ended).unwrap();
    let runs = history::read(&fx.work_dir, STAGE).unwrap();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert!(runs[0].waited_secs >= 1, "{runs:?}");
}

/// Run a child that needs 2 s against a deadline of 1 s; `waits` says whether
/// it reports, once running, that it waits for a slot. Returns the ended record.
fn overdue_job(waits: bool) -> JobRecord {
    let (_dir, work) = state_root();
    let mut runner = HostJobRunner::new(work.clone(), shell(&format!("sleep 2; {PASS}")))
        .with_deadline_override(Duration::from_secs(1));
    let job = queue(&work, STAGE, Utc::now());
    tick_until(&mut runner, &work, STAGE, running);
    if waits {
        let wait = SlotWait {
            waited_ms: 0,
            waiting_since: Some(Utc::now()),
        };
        save_slot_wait(&work, JobKind::Check, STAGE, &job.id, &wait).unwrap();
    }
    tick_until(&mut runner, &work, STAGE, |r| r.state.is_terminal())
}

/// Contract `slot-waits-do-not-count-against-a-job-deadline`.
#[test]
fn slot_waits_do_not_count_against_a_job_deadline() {
    let waited = overdue_job(true);
    assert_eq!(
        waited.state,
        JobState::Passed,
        "a wait for a slot must extend the deadline: {waited:?}"
    );

    let overdue = overdue_job(false);
    assert_eq!(overdue.state, JobState::Failed, "{overdue:?}");
    assert_eq!(overdue.detail.as_deref(), Some("deadline of 1 s passed"));
}

/// Contract `an-exclusive-check-keeps-another-jobs-commands-waiting`.
#[test]
#[serial]
fn an_exclusive_check_keeps_another_jobs_commands_waiting() {
    let marks = Marks::new();
    let command = format!("touch {}; {}", marks.sh("up"), marks.wait("go"));
    let fx = unconfined(StageType::Standard, vec![extended(command, None, true)]);
    let record = fx.record(JobKind::Check, JobState::Running);
    let work_dir = fx.work_dir.as_path();
    // What a second job's command would ask.
    let other = pool(work_dir);

    let result = std::thread::scope(|scope| {
        let job = scope.spawn(|| run_check(work_dir, &record));
        until("the exclusive check is up", || marks.path("up").exists());
        assert!(!slot_free(&other), "another job got a slot beside it");
        std::thread::sleep(Duration::from_millis(300));
        assert!(!slot_free(&other), "another job got a slot after a while");
        marks.write("go");
        job.join().unwrap()
    });

    assert!(result.passed, "{result:?}");
    assert!(slot_free(&other), "the ended check must free its slots");
}

/// The mode of a test job of the fixture's stage whose request carries
/// `exclusive`, or that has no request file.
fn test_job_mode(fx: &Fixture, exclusive: Option<bool>) -> SlotMode {
    let record = JobRecord {
        kind: JobKind::Test,
        ..running_record(STAGE, None)
    };
    test_jobs::save_record(&fx.work_dir, &record).unwrap();
    if let Some(exclusive) = exclusive {
        let request = test_jobs::TestRequest {
            stage_id: STAGE.to_string(),
            command: "true".to_string(),
            dir: PathBuf::from("."),
            timeout_secs: 60,
            tag: None,
            exclusive,
        };
        test_jobs::save_request(&fx.work_dir, STAGE, &record.id, &request).unwrap();
    }
    slot_mode(&fx.work_dir, &record)
}

/// Contract `an-exclusive-test-job-takes-every-slot`.
#[test]
#[serial]
fn an_exclusive_test_job_takes_every_slot() {
    let standard = Fixture::new(StageType::Standard, 2);
    assert_eq!(test_job_mode(&standard, Some(true)), SlotMode::All);
    assert_eq!(test_job_mode(&standard, Some(false)), SlotMode::One);
    assert_eq!(
        test_job_mode(&standard, None),
        SlotMode::One,
        "a missing request asks for nothing"
    );
    let check = standard.record(JobKind::Check, JobState::Running);
    assert_eq!(slot_mode(&standard.work_dir, &check), SlotMode::One);
    drop(standard);

    let integration = Fixture::new(StageType::IntegrationVerify, 2);
    for kind in [JobKind::Check, JobKind::Complete, JobKind::VerdictComplete] {
        let record = integration.record(kind, JobState::Running);
        assert_eq!(
            slot_mode(&integration.work_dir, &record),
            SlotMode::All,
            "{kind:?} of an integration-verify stage"
        );
    }
    for exclusive in [Some(true), Some(false), None] {
        assert_eq!(test_job_mode(&integration, exclusive), SlotMode::All);
    }
}

/// Set the project's ceiling in the state root's `config.toml`.
fn set_project_ceiling(work_dir: &Path, ceiling: usize) {
    let path = work_dir.join("config.toml");
    let mut config = fs::read_to_string(&path).expect("read config.toml");
    config.push_str(&format!("\n[ceilings]\ncheck_commands = {ceiling}\n"));
    fs::write(&path, config).expect("write config.toml");
}

/// Contract `a-job-of-four-criteria-reaches-the-ceiling-and-never-passes-it`.
#[test]
#[serial]
fn a_job_of_four_criteria_reaches_the_ceiling_and_never_passes_it() {
    let marks = Marks::new();
    marks.mkdir("running");
    marks.mkdir("seen");
    marks.write("user-config.toml");
    let _user_config = redirect_user_config(marks.path("user-config.toml"));
    let all = marks.sh("running");
    let criteria = (0..4)
        .map(|i| {
            let own = marks.sh(&format!("running/{i}"));
            let seen = marks.sh(&format!("seen/{i}"));
            simple(format!(
                "touch {own}; sleep 0.4; ls {all} | wc -l > {seen}; sleep 0.2; rm {own}"
            ))
        })
        .collect();
    let fx = unconfined(StageType::Standard, criteria);
    set_project_ceiling(&fx.work_dir, 2);
    assert_eq!(check_commands_in_force(&fx.work_dir), 2, "setup");
    let record = fx.record(JobKind::Check, JobState::Running);

    let result = run_check(&fx.work_dir, &record);

    assert!(result.passed, "{result:?}");
    let seen: Vec<usize> = (0..4)
        .map(|i| {
            let count = fs::read_to_string(marks.path(&format!("seen/{i}"))).expect("a count");
            count.trim().parse().expect("a number")
        })
        .collect();
    assert!(
        seen.iter().all(|&count| count <= 2),
        "more commands than the ceiling ran at once: {seen:?}"
    );
    assert!(
        seen.contains(&2),
        "the job never reached the ceiling: {seen:?}"
    );
}

fn unproven_note() -> String {
    let rspec = registry::by_name("rspec").expect("rspec is registered");
    let note = rerun_note(rspec).expect("an unproven parser has a note");
    assert_eq!(note.lines().count(), 1, "{note}");
    assert!(note.starts_with(UNPROVEN_RERUN_MARK), "{note}");
    assert!(note.contains("rspec"), "{note}");
    let pytest = registry::by_name("pytest").expect("pytest is registered");
    assert_eq!(rerun_note(pytest), None, "a proven parser has no note");
    note
}

/// The result of a narrowed run of `command`.
fn narrowed(command: &str, success: bool) -> CriterionResult {
    let stdout = if success { "1 passed" } else { "1 failed" };
    CriterionResult::new(
        command.to_string(),
        success,
        stdout.to_string(),
        String::new(),
        Some(i32::from(!success)),
        Duration::from_millis(5),
        false,
    )
}

fn progress_of_a_new_job(fx: &Fixture) -> (JobRecord, Progress) {
    let record = fx.record(JobKind::Check, JobState::Running);
    let progress = Progress::new(&fx.work_dir, STAGE, &record.id);
    (record, progress)
}

/// Record the narrowed run `result` of criterion `index` with `note`; check
/// its rerun and its summary against what `Progress::acceptance` writes.
fn narrowed_run_is_recorded(
    fx: &Fixture,
    index: usize,
    result: &CriterionResult,
    rerun: &Rerun,
    note: Option<&str>,
) {
    let (_, plain) = progress_of_a_new_job(fx);
    plain.acceptance(index, result, &[]);
    let (_, progress) = progress_of_a_new_job(fx);

    record_by_name(&progress, index, result, &[], rerun.clone(), note);

    progress.take_failure().unwrap();
    assert_eq!(
        progress.rerun(index),
        *rerun,
        "the next continued run narrows to these tests"
    );
    let plain = plain.outcomes();
    let mut expected: Vec<&str> = plain[0].summary.lines().collect();
    if let Some(note) = note {
        expected.insert(1, note);
    }
    let recorded = progress.outcomes();
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    assert_eq!(recorded[0].label, format!("acceptance-{index}"));
    assert_eq!(recorded[0].passed, result.success);
    assert_eq!(
        recorded[0].summary.lines().collect::<Vec<_>>(),
        expected,
        "the note is the second line and changes no other"
    );
}

/// The report of a passed check whose one criterion, `command`, reran a test by
/// name with `note`; `unproven` is what the job's run facts say.
fn passed_report(fx: &Fixture, command: &str, note: &str, unproven: bool) -> String {
    let (record, progress) = progress_of_a_new_job(fx);
    let result = narrowed(command, true);
    record_by_name(&progress, 0, &result, &[], Rerun::Whole, Some(note));
    let facts = RunFacts {
        class: RunClass::Continued,
        criteria: vec![CriterionFact {
            label: "acceptance-0".to_string(),
            held_pass: false,
            by_name: Some(1),
            unproven,
        }],
    };
    save_run_facts(&fx.work_dir, STAGE, &record.id, &facts).unwrap();
    let criteria = progress.outcomes();
    let filled = command.len() >= SUMMARY_MAX_BYTES;
    assert_eq!(
        criteria[0].summary.contains(UNPROVEN_RERUN_MARK),
        !filled,
        "setup: only a first line that fills the cap leaves no room for the note"
    );
    finished_report(fx, record, criteria)
}

fn finished_report(fx: &Fixture, record: JobRecord, criteria: Vec<CriterionOutcome>) -> String {
    let head = record.head.clone();
    let result = JobResult {
        job_id: record.id.clone(),
        head: head.clone(),
        passed: true,
        criteria,
        error: None,
        policy_hash: None,
    };
    let ended = JobRecord {
        state: JobState::Passed,
        finished_at: Some(Utc::now()),
        ..record
    };
    let site = WaitSite {
        work_dir: &fx.work_dir,
        stage_id: STAGE,
        session_id: SESSION,
        checkout: &fx.worktree,
        knowledge: false,
        kind: JobKind::Check,
        cache: CachePolicy::Use,
        criteria: None,
        contracts: None,
        at_base: false,
        scratch_dir: &fx.work_dir,
        budget: Duration::ZERO,
    };
    let mut out = Vec::new();
    let outcome = WaitOutcome::Finished(Box::new(ended), Some(result));
    wait_report::report(&site, &head, &outcome, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// Contract `a-narrowed-rerun-on-an-unproven-parser-says-so`.
#[test]
#[serial]
fn a_narrowed_rerun_on_an_unproven_parser_says_so() {
    let note = unproven_note();
    let fx = Fixture::new(StageType::Standard, 2);
    let passing = narrowed("bundle exec rspec", true);
    let failing = narrowed("bundle exec rspec spec/b_spec.rb", false);
    let names = Rerun::Tests(vec!["spec/b_spec.rb[1:2]".to_string()]);
    for note in [Some(note.as_str()), None] {
        narrowed_run_is_recorded(&fx, 0, &passing, &Rerun::Whole, note);
        narrowed_run_is_recorded(&fx, 1, &failing, &names, note);
    }

    let marked = "✓ acceptance-0 (rerun by name, unproven parser)";
    let short = "bundle exec rspec";
    let text = passed_report(&fx, short, &note, true);
    assert!(text.lines().any(|line| line == marked), "{text}");

    let text = passed_report(&fx, short, &note, false);
    assert!(
        text.lines().any(|line| line == "✓ acceptance-0"),
        "the mark comes from the run facts, never from the summary: {text}"
    );
    assert!(!text.contains("unproven parser)"), "{text}");

    let long = format!("rspec {}", "x".repeat(SUMMARY_MAX_BYTES));
    let text = passed_report(&fx, &long, &note, true);
    assert!(
        text.lines().any(|line| line == marked),
        "a first line that fills the summary must not lose the suffix: {text}"
    );
}
