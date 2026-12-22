//! Remembering ended runs and answering a later request from them.

use std::fs;

use chrono::Utc;
use serial_test::serial;
use tempfile::TempDir;

use super::*;
use crate::host_verify::digest::tree_digest;
use crate::host_verify::store::{job_dir, load_job_file, load_result, save_current, save_result};
use crate::host_verify::submit::{submit, Submission};
use crate::host_verify::tests_complete_support::{git, Fixture, STAGE};
use crate::host_verify::{CriterionOutcome, RunOrigin};
use crate::models::stage::Stage;
use crate::models::stage::StageType;

fn outcome(label: &str, log: Option<&str>) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed: false,
        summary: format!("{label} failed"),
        log: log.map(str::to_string),
        duration_ms: Some(1),
        origin: Some(RunOrigin::Ran),
    }
}

fn request<'a>(
    kind: JobKind,
    id: &'a str,
    (head, digest): (&'a str, &'a str),
    criteria: Option<Vec<usize>>,
) -> SubmitRequest<'a> {
    SubmitRequest {
        stage_id: STAGE,
        session_id: "session-b",
        request_id: id,
        kind,
        head,
        tree_digest: digest,
        cache: CachePolicy::Use,
        criteria,
    }
}

struct Tree {
    head: String,
    digest: String,
}

fn tree(fx: &Fixture) -> Tree {
    Tree {
        head: fx.head(),
        digest: tree_digest(&fx.worktree).unwrap(),
    }
}

/// Queue a job on the fixture's tree and note its inputs, as `submit` does.
fn queue(
    fx: &Fixture,
    kind: JobKind,
    criteria: Option<Vec<usize>>,
    cache: CachePolicy,
) -> JobRecord {
    let tree = tree(fx);
    let mut req = request(kind, "r1", (&tree.head, &tree.digest), criteria);
    req.cache = cache;
    let Submission::Queued(record) = submit(&fx.work_dir, &req, Utc::now()).unwrap() else {
        panic!("the request must queue");
    };
    note_gate_inputs(&fx.work_dir, &record);
    record
}

/// End `record` in `state` with a result of `criteria`; the result is saved.
fn end(
    fx: &Fixture,
    record: &JobRecord,
    state: JobState,
    criteria: Vec<CriterionOutcome>,
) -> JobRecord {
    let mut ended = record.clone();
    ended.state = state;
    ended.started_at = Some(Utc::now());
    ended.finished_at = Some(Utc::now());
    save_current(&fx.work_dir, &ended).unwrap();
    let result = JobResult {
        job_id: ended.id.clone(),
        head: ended.head.clone(),
        passed: state == JobState::Passed,
        criteria,
        error: None,
        policy_hash: None,
    };
    save_result(&fx.work_dir, STAGE, &result).unwrap();
    ended
}

fn failed_check(fx: &Fixture) -> JobRecord {
    let queued = queue(fx, JobKind::Check, None, CachePolicy::Use);
    end(
        fx,
        &queued,
        JobState::Failed,
        vec![outcome("acceptance-0", None)],
    )
}

fn selection_request<'a>(pair: (&'a str, &'a str), cache: CachePolicy) -> SubmitRequest<'a> {
    SubmitRequest {
        cache,
        ..request(JobKind::Check, "r2", pair, Some(vec![0, 1]))
    }
}

fn answer_for(fx: &Fixture, kind: JobKind, criteria: Option<Vec<usize>>) -> Option<RecordedAnswer> {
    let tree = tree(fx);
    let req = request(kind, "r2", (&tree.head, &tree.digest), criteria);
    recorded_answer(&fx.work_dir, &req, Utc::now())
}

#[test]
fn keys_name_kind_and_selection() {
    assert_eq!(
        recorded_key(JobKind::Check, None).as_deref(),
        Some("check-all")
    );
    assert_eq!(
        recorded_key(JobKind::Complete, None).as_deref(),
        Some("complete")
    );
    assert_eq!(
        recorded_key(JobKind::Complete, Some(&[1])).as_deref(),
        Some("complete")
    );
    let subset = recorded_key(JobKind::Check, Some(&[2, 0, 2])).unwrap();
    assert_eq!(subset, recorded_key(JobKind::Check, Some(&[0, 2])).unwrap());
    assert_ne!(subset, recorded_key(JobKind::Check, Some(&[0])).unwrap());
    assert!(subset.starts_with("check-") && subset.len() == "check-".len() + 16);
    assert_eq!(recorded_key(JobKind::Check, Some(&[])), None);
    assert_eq!(recorded_key(JobKind::Freeze, None), None);
    assert_eq!(recorded_key(JobKind::VerdictComplete, None), None);
}

#[test]
fn the_recorded_from_file_name_is_a_seam() {
    // Stage gate-results' `host_verify/history.rs` reads the same job file
    // through its own private constant to tell an answered job from a run, so
    // renaming this file changes the statistics; both stages pin the literal.
    assert_eq!(RECORDED_FROM_FILE, "recorded-from");
}

#[test]
#[serial]
fn a_finished_full_check_is_remembered() {
    let fx = Fixture::new(StageType::Standard, 2);
    let source = failed_check(&fx);
    remember_run(&fx.work_dir, &source).unwrap();
    let run = last_full_check(&fx.work_dir, STAGE)
        .unwrap()
        .expect("remembered");
    assert_eq!(run.record, source);
    assert_eq!(run.result.job_id, source.id);
    let stage = fx.load_stage();
    assert_eq!(run.inputs, gate_inputs(&stage, &fx.work_dir).unwrap());
    assert!(load_recorded(&fx.work_dir, STAGE, "complete")
        .unwrap()
        .is_none());
}

#[test]
#[serial]
fn an_error_result_is_not_remembered() {
    let fx = Fixture::new(StageType::Standard, 2);
    let source = failed_check(&fx);
    let mut result = load_result(&fx.work_dir, STAGE, &source.id)
        .unwrap()
        .unwrap();
    result.error = Some("pipeline broke".to_string());
    save_result(&fx.work_dir, STAGE, &result).unwrap();
    remember_run(&fx.work_dir, &source).unwrap();
    assert!(last_full_check(&fx.work_dir, STAGE).unwrap().is_none());
}

#[test]
#[serial]
fn a_job_without_noted_inputs_is_not_remembered() {
    let fx = Fixture::new(StageType::Standard, 2);
    let source = failed_check(&fx);
    let noted = job_dir(&fx.work_dir, STAGE, &source.id)
        .unwrap()
        .join(INPUTS_FILE);
    fs::remove_file(noted).unwrap();
    remember_run(&fx.work_dir, &source).unwrap();
    assert!(last_full_check(&fx.work_dir, STAGE).unwrap().is_none());
}

#[test]
#[serial]
fn inputs_that_moved_during_the_run_are_not_remembered() {
    let fx = Fixture::new(StageType::Standard, 2);
    let queued = queue(&fx, JobKind::Check, None, CachePolicy::Use);
    let reviews = fx.work_dir.join("reviews").join(STAGE);
    fs::create_dir_all(&reviews).unwrap();
    fs::write(reviews.join("integrity.json"), b"{}").unwrap();
    let source = end(
        &fx,
        &queued,
        JobState::Failed,
        vec![outcome("acceptance-0", None)],
    );
    remember_run(&fx.work_dir, &source).unwrap();
    assert!(last_full_check(&fx.work_dir, STAGE).unwrap().is_none());
}

#[test]
#[serial]
fn an_older_submission_does_not_replace_a_newer_one() {
    let fx = Fixture::new(StageType::Standard, 2);
    let older = failed_check(&fx);
    let queued = queue(&fx, JobKind::Check, None, CachePolicy::Refresh);
    let newer = end(&fx, &queued, JobState::Passed, Vec::new());
    assert!(newer.submission_order > older.submission_order);
    remember_run(&fx.work_dir, &newer).unwrap();
    remember_run(&fx.work_dir, &older).unwrap();
    let run = last_full_check(&fx.work_dir, STAGE).unwrap().unwrap();
    assert_eq!(run.record.id, newer.id);
}

#[test]
#[serial]
fn the_answer_needs_the_same_head_tree_selection_and_inputs() {
    let fx = Fixture::new(StageType::Standard, 2);
    let source = end(
        &fx,
        &queue(&fx, JobKind::Check, Some(vec![1, 0]), CachePolicy::Use),
        JobState::Failed,
        vec![outcome("acceptance-0", None)],
    );
    remember_run(&fx.work_dir, &source).unwrap();
    assert!(answer_for(&fx, JobKind::Check, Some(vec![0, 1, 1])).is_some());
    assert!(answer_for(&fx, JobKind::Check, Some(vec![0])).is_none());
    assert!(answer_for(&fx, JobKind::Check, None).is_none());
    assert!(answer_for(&fx, JobKind::Complete, None).is_none());

    let tree = tree(&fx);
    let other = "f".repeat(40);
    let digest = "e".repeat(64);
    let req = selection_request;
    let lookup = |req: &SubmitRequest<'_>| recorded_answer(&fx.work_dir, req, Utc::now());
    assert!(lookup(&req((&other, &tree.digest), CachePolicy::Use)).is_none());
    assert!(lookup(&req((&tree.head, &digest), CachePolicy::Use)).is_none());
    assert!(lookup(&req((&tree.head, &tree.digest), CachePolicy::Refresh)).is_none());
    assert!(lookup(&req((&tree.head, &tree.digest), CachePolicy::Use)).is_some());

    let reviews = fx.work_dir.join("reviews").join(STAGE);
    fs::create_dir_all(&reviews).unwrap();
    fs::write(reviews.join("impact.json"), b"{}").unwrap();
    assert!(lookup(&req((&tree.head, &tree.digest), CachePolicy::Use)).is_none());
}

#[test]
#[serial]
fn the_answer_is_terminal_and_keeps_the_source_order() {
    let fx = Fixture::new(StageType::Standard, 2);
    let source = failed_check(&fx);
    remember_run(&fx.work_dir, &source).unwrap();
    let answer = answer_for(&fx, JobKind::Check, None).expect("answered");
    assert_ne!(answer.record.id, source.id);
    assert_eq!(answer.record.state, JobState::Failed);
    assert_eq!(answer.record.submission_order, source.submission_order);
    assert_eq!(answer.record.requests, ["r2"]);
    assert_eq!(answer.record.session_id, "session-b");
    assert_eq!(answer.result.job_id, answer.record.id);
    assert_eq!(answer.result.criteria, vec![outcome("acceptance-0", None)]);
    assert_eq!(answer.from.job_id, source.id);
    assert_eq!(answer.from.finished_at, source.finished_at);
}

#[test]
#[serial]
fn the_recorded_line_names_the_source_and_the_command() {
    let fx = Fixture::new(StageType::Standard, 2);
    let check = failed_check(&fx);
    remember_run(&fx.work_dir, &check).unwrap();
    let answer = answer_for(&fx, JobKind::Check, None).unwrap();
    persist_recorded_answer(&fx.work_dir, &answer).unwrap();
    let line = recorded_line(&fx.work_dir, &answer.record)
        .unwrap()
        .expect("a line");
    assert!(line.starts_with("Recorded: nothing ran. Job "), "{line}");
    assert!(
        line.contains(&check.id) && line.contains(" and ended at "),
        "{line}"
    );
    assert!(
        line.ends_with("loom check stage-a --rerun runs it again."),
        "{line}"
    );
    assert_eq!(recorded_line(&fx.work_dir, &check).unwrap(), None);

    let queued = queue(&fx, JobKind::Complete, None, CachePolicy::Use);
    let complete = end(&fx, &queued, JobState::Passed, Vec::new());
    remember_run(&fx.work_dir, &complete).unwrap();
    let answer = answer_for(&fx, JobKind::Complete, None).unwrap();
    persist_recorded_answer(&fx.work_dir, &answer).unwrap();
    let line = recorded_line(&fx.work_dir, &answer.record)
        .unwrap()
        .unwrap();
    assert!(
        line.contains("loom stage complete stage-a --no-cache runs it again."),
        "{line}"
    );
}

#[test]
#[serial]
fn gate_inputs_change_with_a_memory_note_and_a_target_move() {
    let fx = Fixture::new(StageType::Standard, 2);
    let stage = fx.load_stage();
    let digest = || gate_inputs(&stage, &fx.work_dir).unwrap();
    let before = digest();
    let memory = fx.work_dir.join("memory");
    fs::create_dir_all(&memory).unwrap();
    let journal = memory.join(format!("{STAGE}.md"));
    let mut text = fs::read_to_string(&journal).unwrap_or_default();
    text.push_str("- note: x\n");
    fs::write(&journal, text).unwrap();
    let noted = digest();
    assert_ne!(noted, before);
    git(&fx.repo, &["commit", "-q", "--allow-empty", "-m", "moved"]);
    let moved = digest();
    assert_ne!(moved, noted);
    fs::write(fx.worktree.join("changed.txt"), "new bytes\n").unwrap();
    assert_eq!(digest(), moved);
}

#[test]
fn gate_inputs_of_a_bare_state_root_have_no_target_tip() {
    let dir = TempDir::new().unwrap();
    let work = dir.path().join(".loom").join("work");
    fs::create_dir_all(&work).unwrap();
    let stage = Stage {
        id: STAGE.to_string(),
        name: STAGE.to_string(),
        ..Default::default()
    };
    assert!(gate_inputs(&stage, &work).is_ok());
    assert_eq!(inputs::target_tip(&work).unwrap(), None);
}

fn answered_with_logs(fx: &Fixture, logs: &[(&str, Option<&str>)]) -> RecordedAnswer {
    let queued = queue(fx, JobKind::Check, None, CachePolicy::Use);
    let criteria = logs
        .iter()
        .map(|(label, log)| outcome(label, *log))
        .collect();
    let source = end(fx, &queued, JobState::Failed, criteria);
    for (label, log) in logs {
        if let Some(log) = log {
            let stem = log.strip_suffix(".log").unwrap();
            store::save_criterion_log(&fx.work_dir, STAGE, &source.id, stem, label.as_bytes())
                .unwrap();
        }
    }
    remember_run(&fx.work_dir, &source).unwrap();
    let answer = answer_for(fx, JobKind::Check, None).expect("answered");
    persist_recorded_answer(&fx.work_dir, &answer).unwrap();
    answer
}

#[test]
#[serial]
fn the_answer_carries_the_source_logs() {
    let fx = Fixture::new(StageType::Standard, 2);
    let logs = [
        ("acceptance-0", Some("acceptance-0.log")),
        ("contract:a", Some("contract:a.log")),
    ];
    let answer = answered_with_logs(&fx, &logs);
    let saved = load_result(&fx.work_dir, STAGE, &answer.record.id)
        .unwrap()
        .unwrap();
    let dir = job_dir(&fx.work_dir, STAGE, &answer.record.id).unwrap();
    for ((label, log), outcome) in logs.iter().zip(&saved.criteria) {
        assert_eq!(outcome.log.as_deref(), *log);
        assert_eq!(fs::read(dir.join(log.unwrap())).unwrap(), label.as_bytes());
    }
}

#[test]
#[serial]
fn a_missing_source_log_is_dropped_from_the_answer() {
    let fx = Fixture::new(StageType::Standard, 2);
    let queued = queue(&fx, JobKind::Check, None, CachePolicy::Use);
    let criteria = vec![outcome("acceptance-0", Some("acceptance-0.log"))];
    let source = end(&fx, &queued, JobState::Failed, criteria);
    remember_run(&fx.work_dir, &source).unwrap();
    let answer = answer_for(&fx, JobKind::Check, None).expect("answered");
    persist_recorded_answer(&fx.work_dir, &answer).unwrap();
    let saved = load_result(&fx.work_dir, STAGE, &answer.record.id)
        .unwrap()
        .unwrap();
    assert_eq!(saved.criteria.len(), 1);
    assert_eq!(saved.criteria[0].log, None);
    assert_eq!(saved.criteria[0].summary, "acceptance-0 failed");
    let name = "acceptance-0.log";
    assert_eq!(
        load_job_file(&fx.work_dir, STAGE, &answer.record.id, name).unwrap(),
        None
    );
}

#[test]
#[serial]
fn forget_drops_the_remembered_runs_and_the_daemons_markers() {
    let fx = Fixture::new(StageType::Standard, 2);
    let source = failed_check(&fx);
    remember_run(&fx.work_dir, &source).unwrap();
    let stage_dir = fx.work_dir.join("verification").join(STAGE);
    let markers = ["autorun.json", "autorun-quiet.json"];
    for name in markers {
        fs::write(stage_dir.join(name), b"{}").unwrap();
    }

    crate::host_verify::results::forget(&fx.work_dir, STAGE).unwrap();

    assert!(last_full_check(&fx.work_dir, STAGE).unwrap().is_none());
    for name in markers {
        assert!(!stage_dir.join(name).exists(), "{name}");
    }
}

#[test]
#[serial]
fn a_run_that_ended_before_forget_is_not_remembered_after_it() {
    let fx = Fixture::new(StageType::Standard, 2);
    let source = failed_check(&fx);

    crate::host_verify::results::forget(&fx.work_dir, STAGE).unwrap();
    remember_run(&fx.work_dir, &source).unwrap();
    assert!(last_full_check(&fx.work_dir, STAGE).unwrap().is_none());

    let later = failed_check(&fx);
    remember_run(&fx.work_dir, &later).unwrap();
    let run = last_full_check(&fx.work_dir, STAGE).unwrap();
    assert_eq!(run.map(|run| run.record.id), Some(later.id));
}

#[test]
#[serial]
fn a_malformed_remembered_run_counts_as_absent() {
    let fx = Fixture::new(StageType::Standard, 2);
    let source = failed_check(&fx);
    let stored = fx
        .work_dir
        .join("verification")
        .join(STAGE)
        .join("recorded-check-all.json");
    fs::write(&stored, b"{not json").unwrap();

    assert!(last_full_check(&fx.work_dir, STAGE).unwrap().is_none());
    remember_run(&fx.work_dir, &source).unwrap();
    let run = last_full_check(&fx.work_dir, STAGE).unwrap();
    assert_eq!(run.map(|run| run.record.id), Some(source.id));
}

#[test]
#[serial]
fn an_answered_subset_names_its_criteria_in_the_rerun_command() {
    let fx = Fixture::new(StageType::Standard, 2);
    let queued = queue(&fx, JobKind::Check, Some(vec![0, 2]), CachePolicy::Use);
    let outcomes = vec![outcome("acceptance-0", None)];
    let source = end(&fx, &queued, JobState::Failed, outcomes);
    remember_run(&fx.work_dir, &source).unwrap();
    let answer = answer_for(&fx, JobKind::Check, Some(vec![0, 2])).expect("an answer");
    persist_recorded_answer(&fx.work_dir, &answer).unwrap();

    let line = recorded_line(&fx.work_dir, &answer.record)
        .unwrap()
        .unwrap();

    let command = "loom check stage-a --criterion 0 --criterion 2 --rerun runs it again.";
    assert!(line.ends_with(command), "{line}");
}

#[test]
#[serial]
fn a_contract_failure_outdates_only_the_full_checks_from_before_it() {
    let fx = Fixture::new(StageType::Standard, 2);
    let check = failed_check(&fx);
    remember_run(&fx.work_dir, &check).unwrap();
    let queued = queue(&fx, JobKind::Complete, None, CachePolicy::Use);
    let failed = end(&fx, &queued, JobState::Failed, Vec::new());
    remember_run(&fx.work_dir, &failed).unwrap();
    let last = || last_full_check(&fx.work_dir, STAGE).unwrap();

    outdate_full_checks(&fx.work_dir, &check).unwrap();
    assert!(last().is_some(), "a check answers for its own failure");
    outdate_full_checks(&fx.work_dir, &failed).unwrap();
    outdate_full_checks(&fx.work_dir, &check).unwrap();
    assert_eq!(last(), None, "an older failure does not bring it back");
    assert!(answer_for(&fx, JobKind::Check, None).is_none());
    remember_run(&fx.work_dir, &check).unwrap();
    assert_eq!(last(), None, "nor does remembering it late");
    let complete = answer_for(&fx, JobKind::Complete, None);
    assert_eq!(complete.unwrap().from.job_id, failed.id);

    let later = failed_check(&fx);
    remember_run(&fx.work_dir, &later).unwrap();
    assert_eq!(last().unwrap().record, later);
}
