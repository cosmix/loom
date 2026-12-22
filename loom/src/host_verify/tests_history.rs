//! The gate run history: which jobs are written and which outcomes a line keeps.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{Duration, TimeZone, Utc};
use tempfile::TempDir;

use super::history::{read, record_ended, GateRun, HISTORY_FILE, MAX_RUN_CRITERIA};
use super::results::{save_run_facts, CriterionFact, RunClass, RunFacts};
use super::slot_wait::{save_slot_wait, SlotWait};
use super::store::{
    append_progress, job_dir, save_current, save_job_file, save_result, VERIFICATION_DIR,
};
use super::{new_job_id, CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "alpha";

fn state_root() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let work = dir.path().join(".loom").join("work");
    fs::create_dir_all(&work).unwrap();
    (dir, work)
}

fn job(kind: JobKind, state: JobState) -> JobRecord {
    let now = Utc.with_ymd_and_hms(2026, 11, 21, 9, 0, 0).unwrap();
    JobRecord {
        id: new_job_id(),
        submission_order: 1,
        stage_id: STAGE.to_string(),
        session_id: "session-a".to_string(),
        kind,
        head: "a".repeat(40),
        tree_digest: "b".repeat(64),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        at_base: false,
        state,
        requests: vec!["r1".to_string()],
        queued_at: now,
        started_at: Some(now),
        finished_at: Some(now),
        pid: None,
        detail: None,
    }
}

fn outcome(label: &str, ms: u64) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed: true,
        summary: "cargo test --manifest-path /secret/Cargo.toml".to_string(),
        log: None,
        duration_ms: Some(ms),
        origin: Some(RunOrigin::Ran),
    }
}

fn save(work: &Path, record: &JobRecord, criteria: Vec<CriterionOutcome>) {
    let result = JobResult {
        job_id: record.id.clone(),
        head: record.head.clone(),
        passed: record.state == JobState::Passed,
        criteria,
        error: None,
        policy_hash: None,
    };
    save_result(work, STAGE, &result).unwrap();
}

/// Records a passed check holding `criteria` and returns the one stored run.
fn recorded(criteria: Vec<CriterionOutcome>) -> GateRun {
    let (_dir, work) = state_root();
    let check = job(JobKind::Check, JobState::Passed);
    save(&work, &check, criteria);
    record_ended(&work, &check).unwrap();
    let mut runs = read(&work, STAGE).unwrap();
    assert_eq!(runs.len(), 1, "{runs:?}");
    runs.remove(0)
}

fn labels(run: &GateRun) -> Vec<&str> {
    run.criteria
        .iter()
        .map(|criterion| criterion.label.as_str())
        .collect()
}

fn history_text(work: &Path) -> String {
    let path = work.join(VERIFICATION_DIR).join(STAGE).join(HISTORY_FILE);
    fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn checks_and_completions_are_written_and_a_freeze_is_not() {
    let (_dir, work) = state_root();
    for kind in [
        JobKind::Check,
        JobKind::Complete,
        JobKind::VerdictComplete,
        JobKind::Freeze,
    ] {
        let record = job(kind, JobState::Passed);
        save(&work, &record, vec![outcome("acceptance-0", 5)]);
        record_ended(&work, &record).unwrap();
    }
    let kinds: Vec<JobKind> = read(&work, STAGE).unwrap().iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        [JobKind::Check, JobKind::Complete, JobKind::VerdictComplete]
    );
    assert_eq!(history_text(&work).lines().count(), 3);
    assert!(!history_text(&work).contains("secret"), "no command text");
}

#[test]
fn contracts_base_and_unfinished_jobs_write_nothing() {
    let (_dir, work) = state_root();
    let mut contracts = job(JobKind::Check, JobState::Passed);
    contracts.contracts = true;
    let mut at_base = job(JobKind::Check, JobState::Passed);
    at_base.at_base = true;
    let queued = job(JobKind::Check, JobState::Queued);
    let running = job(JobKind::Complete, JobState::Running);
    for record in [contracts, at_base, queued, running] {
        record_ended(&work, &record).unwrap();
    }
    assert_eq!(history_text(&work), "");
    assert_eq!(read(&work, STAGE).unwrap(), Vec::new());
}

#[test]
fn a_job_with_only_progress_is_recorded_with_its_outcomes() {
    let (_dir, work) = state_root();
    let cancelled = job(JobKind::Check, JobState::Cancelled);
    // Saving the record creates the job directory the progress is written in.
    save_current(&work, &cancelled).unwrap();
    append_progress(&work, STAGE, &cancelled.id, &outcome("acceptance-2", 7)).unwrap();
    record_ended(&work, &cancelled).unwrap();
    let runs = read(&work, STAGE).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].state, JobState::Cancelled);
    assert_eq!(labels(&runs[0]), ["acceptance-2"]);
}

#[test]
fn an_unloadable_result_gives_a_run_without_criteria() {
    let (_dir, work) = state_root();
    let failed = job(JobKind::Complete, JobState::Failed);
    save(&work, &failed, vec![outcome("acceptance-0", 5)]);
    let directory = job_dir(&work, STAGE, &failed.id).unwrap();
    fs::write(directory.join("result.json"), "not json").unwrap();
    record_ended(&work, &failed).unwrap();
    let runs = read(&work, STAGE).unwrap();
    assert_eq!(runs.len(), 1);
    assert!(runs[0].criteria.is_empty(), "{runs:?}");
}

#[test]
fn only_canonical_acceptance_labels_are_kept() {
    let run = recorded(
        [
            "acceptance-3x",
            "acceptance-03",
            "acceptance-+3",
            "acceptance-",
            "goal-backward",
            "acceptance-3",
        ]
        .into_iter()
        .map(|label| outcome(label, 5))
        .collect(),
    );
    assert_eq!(labels(&run), ["acceptance-3"]);
}

fn numbered(count: usize) -> Vec<CriterionOutcome> {
    (0..count)
        .map(|index| outcome(&format!("acceptance-{index}"), 10))
        .collect()
}

#[test]
fn a_run_within_the_cap_keeps_every_outcome() {
    assert_eq!(recorded(numbered(65)).criteria.len(), 65);
}

#[test]
fn a_run_over_the_cap_keeps_its_slowest_outcomes_in_index_order() {
    let mut outcomes = numbered(MAX_RUN_CRITERIA + 1);
    outcomes[MAX_RUN_CRITERIA].duration_ms = Some(9_000);
    let run = recorded(outcomes);
    assert_eq!(run.criteria.len(), MAX_RUN_CRITERIA);
    let labels = labels(&run);
    assert_eq!(labels.last(), Some(&"acceptance-256"));
    // Of the equally fast ones, the highest index goes.
    assert!(!labels.contains(&"acceptance-255"));
    assert_eq!(labels.first(), Some(&"acceptance-0"));
}

#[test]
fn a_job_recorded_twice_reads_as_one_run() {
    let (_dir, work) = state_root();
    let check = job(JobKind::Check, JobState::Passed);
    record_ended(&work, &check).unwrap();
    record_ended(&work, &check).unwrap();
    assert_eq!(history_text(&work).lines().count(), 2);
    assert_eq!(read(&work, STAGE).unwrap().len(), 1);
}

#[test]
fn a_stage_id_that_leaves_the_directory_is_refused() {
    let (_dir, work) = state_root();
    let mut record = job(JobKind::Check, JobState::Passed);
    record.stage_id = "..".to_string();
    assert!(record_ended(&work, &record).is_err());
    assert!(read(&work, "../alpha").is_err());
    assert!(!work.join(HISTORY_FILE).exists());
}

#[test]
fn a_run_records_its_class_and_the_seconds_it_waited() {
    let (_dir, work) = state_root();
    let mut continued = job(JobKind::Check, JobState::Passed);
    continued.started_at = Some(continued.queued_at + Duration::seconds(40));
    continued.finished_at = Some(continued.queued_at + Duration::seconds(50));
    save(&work, &continued, vec![outcome("acceptance-0", 10)]);
    let facts = RunFacts {
        class: RunClass::Continued,
        criteria: Vec::new(),
    };
    save_run_facts(&work, STAGE, &continued.id, &facts).unwrap();
    record_ended(&work, &continued).unwrap();

    let no_facts = job(JobKind::Check, JobState::Passed);
    save(&work, &no_facts, vec![outcome("acceptance-0", 10)]);
    record_ended(&work, &no_facts).unwrap();

    let runs = read(&work, STAGE).unwrap();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0].class, RunClass::Continued);
    assert_eq!(runs[0].waited_secs, 40);
    assert_eq!(runs[1].class, RunClass::First);
    assert_eq!(runs[1].waited_secs, 0);
    assert!(!runs[1].criteria[0].held_pass);
    assert_eq!(runs[1].criteria[0].by_name, None);
}

#[test]
fn a_run_adds_the_seconds_its_commands_waited_for_a_slot() {
    let (_dir, work) = state_root();
    let mut check = job(JobKind::Check, JobState::Passed);
    check.started_at = Some(check.queued_at + Duration::seconds(10));
    check.finished_at = Some(check.queued_at + Duration::seconds(15));
    save(&work, &check, vec![outcome("acceptance-0", 10)]);
    let wait = SlotWait {
        waited_ms: 2_500,
        waiting_since: None,
    };
    save_slot_wait(&work, check.kind, STAGE, &check.id, &wait).unwrap();
    record_ended(&work, &check).unwrap();

    let runs = read(&work, STAGE).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].waited_secs, 12);
}

#[test]
fn a_criterion_takes_its_facts_by_label() {
    let (_dir, work) = state_root();
    let check = job(JobKind::Check, JobState::Failed);
    save(
        &work,
        &check,
        vec![outcome("acceptance-0", 10), outcome("acceptance-1", 20)],
    );
    let facts = RunFacts {
        class: RunClass::Continued,
        criteria: vec![CriterionFact {
            label: "acceptance-1".to_string(),
            held_pass: true,
            by_name: Some(3),
            unproven: false,
        }],
    };
    save_run_facts(&work, STAGE, &check.id, &facts).unwrap();
    record_ended(&work, &check).unwrap();

    let runs = read(&work, STAGE).unwrap();
    assert_eq!(runs.len(), 1);
    let first = &runs[0].criteria[0];
    let second = &runs[0].criteria[1];
    assert_eq!(
        (first.label.as_str(), first.held_pass, first.by_name),
        ("acceptance-0", false, None)
    );
    assert_eq!(
        (second.label.as_str(), second.held_pass, second.by_name),
        ("acceptance-1", true, Some(3))
    );
}

#[test]
fn a_job_with_a_recorded_from_file_is_recorded_as_answered() {
    let (_dir, work) = state_root();
    let check = job(JobKind::Check, JobState::Passed);
    save(&work, &check, vec![outcome("acceptance-0", 10)]);
    let facts = RunFacts {
        class: RunClass::Forced,
        criteria: Vec::new(),
    };
    save_run_facts(&work, STAGE, &check.id, &facts).unwrap();
    save_job_file(&work, STAGE, &check.id, "recorded-from", b"prev-job").unwrap();
    record_ended(&work, &check).unwrap();

    let runs = read(&work, STAGE).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].class, RunClass::Answered);
}

fn fact(label: &str, by_name: Option<u32>, unproven: bool) -> CriterionFact {
    CriterionFact {
        label: label.to_string(),
        held_pass: false,
        by_name,
        unproven,
    }
}

#[test]
fn the_history_line_takes_the_mark_from_the_run_facts() {
    let (_dir, work) = state_root();
    let check = job(JobKind::Check, JobState::Passed);
    let mut short = outcome("acceptance-0", 10);
    short.summary = "rspec".to_string();
    let mut quoted = outcome("acceptance-1", 10);
    quoted.summary = format!("cargo test\n{}", crate::testrun::UNPROVEN_RERUN_MARK);
    save(
        &work,
        &check,
        vec![short, quoted, outcome("acceptance-2", 10)],
    );
    let facts = RunFacts {
        class: RunClass::Continued,
        criteria: vec![
            fact("acceptance-0", Some(1), true),
            fact("acceptance-1", Some(1), false),
            fact("acceptance-2", None, true),
        ],
    };
    save_run_facts(&work, STAGE, &check.id, &facts).unwrap();
    record_ended(&work, &check).unwrap();

    let plain = job(JobKind::Check, JobState::Passed);
    save(&work, &plain, vec![outcome("acceptance-0", 10)]);
    record_ended(&work, &plain).unwrap();

    let runs = read(&work, STAGE).unwrap();
    assert_eq!(runs.len(), 2);
    let marks: Vec<bool> = runs[0].criteria.iter().map(|c| c.unproven).collect();
    assert_eq!(marks, [true, false, false]);
    let text = history_text(&work);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(!lines[1].contains("\"unproven\""), "{}", lines[1]);
}
