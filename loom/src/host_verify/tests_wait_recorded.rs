//! Recorded-result answers reported by `wait`: the `Recorded:` line after the
//! report, and acceptance log excerpts copied into the answer's job directory.

use std::path::Path;
use std::time::Duration;

use chrono::Utc;

use crate::fs::stage_store::save_stage;
use crate::host_verify::digest::{head, tree_digest};
use crate::host_verify::store::{job_dir, save_criterion_log, save_current, save_result};
use crate::host_verify::submit::recorded::{
    note_gate_inputs, persist_recorded_answer, recorded_answer, remember_run, RecordedAnswer,
};
use crate::host_verify::submit::SubmitRequest;
use crate::host_verify::tests_wait::{fixture, result, Fx, OLD_JOB, STAGE};
use crate::host_verify::{CriterionOutcome, JobKind, JobRecord, JobState, RunOrigin};
use crate::models::stage::Stage;
use crate::verify::criteria::CachePolicy;

fn failed_outcome(label: &str, summary: &str, log: Option<String>) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed: false,
        summary: summary.to_string(),
        log,
        duration_ms: Some(1),
        origin: Some(RunOrigin::Ran),
    }
}

fn save_source(fx: &Fx) -> JobRecord {
    let stage = Stage {
        id: STAGE.into(),
        name: STAGE.into(),
        ..Stage::default()
    };
    save_stage(&stage, &fx.work_dir).unwrap();
    let mut source = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    let now = Utc::now();
    source.started_at = Some(now);
    source.finished_at = Some(now);
    save_current(&fx.work_dir, &source).unwrap();
    source
}

fn finish_and_answer(
    fx: &Fx,
    source: &JobRecord,
    criteria: Vec<CriterionOutcome>,
) -> RecordedAnswer {
    note_gate_inputs(&fx.work_dir, source);
    save_result(&fx.work_dir, STAGE, &result(source, criteria)).unwrap();
    remember_run(&fx.work_dir, source).unwrap();
    let head = head(&fx.checkout).unwrap();
    let digest = tree_digest(&fx.checkout).unwrap();
    let req = SubmitRequest {
        stage_id: STAGE,
        session_id: "session-1",
        request_id: "r1",
        kind: JobKind::Check,
        head: &head,
        tree_digest: &digest,
        cache: CachePolicy::Use,
        criteria: None,
    };
    let answer = recorded_answer(&fx.work_dir, &req, Utc::now()).expect("recorded answer");
    persist_recorded_answer(&fx.work_dir, &answer).unwrap();
    save_current(&fx.work_dir, &answer.record).unwrap();
    answer
}

#[test]
fn a_recorded_answer_prints_the_recorded_line_after_the_report() {
    let fx = fixture();
    fx.request("r1");
    let source = save_source(&fx);
    finish_and_answer(
        &fx,
        &source,
        vec![failed_outcome("acceptance-0", "boom", None)],
    );

    let (_, text) = fx.call(Duration::ZERO, false, "r9");

    let mut lines = text.lines();
    let first = lines.next().unwrap_or_default();
    assert!(first.starts_with("Host job: failed"), "{text}");
    let recorded = lines
        .find(|line| line.starts_with("Recorded: nothing ran."))
        .unwrap_or_else(|| panic!("expected Recorded line after report:\n{text}"));
    assert!(recorded.contains(&source.id), "{recorded}");
    assert!(recorded.contains("--rerun"), "{recorded}");
}

#[test]
fn a_fresh_result_prints_no_recorded_line() {
    let fx = fixture();
    fx.request("r1");
    let failed = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    save_current(&fx.work_dir, &failed).unwrap();
    save_result(
        &fx.work_dir,
        STAGE,
        &result(&failed, vec![failed_outcome("acceptance-0", "boom", None)]),
    )
    .unwrap();

    let (_, text) = fx.call(Duration::ZERO, false, "r9");

    assert!(text.starts_with("Host job: failed"), "{text}");
    assert!(!text.contains("Recorded:"), "{text}");
}

#[test]
fn a_recorded_failure_prints_the_acceptance_excerpt_of_its_source() {
    let fx = fixture();
    fx.request("r1");
    let source = save_source(&fx);
    let log_body = "distinctive-alpha\ndistinctive-beta\ndistinctive-gamma\n";
    let log = save_criterion_log(
        &fx.work_dir,
        STAGE,
        &source.id,
        "acceptance-0",
        log_body.as_bytes(),
    )
    .unwrap();
    let answer = finish_and_answer(
        &fx,
        &source,
        vec![failed_outcome("acceptance-0", "boom", Some(log))],
    );

    let (_, text) = fx.call(Duration::ZERO, false, "r9");

    let header = text
        .lines()
        .find(|line| line.contains("output (full log: "))
        .unwrap_or_else(|| panic!("expected output header in:\n{text}"));
    let path_str = header
        .split("output (full log: ")
        .nth(1)
        .and_then(|rest| rest.strip_suffix("):"))
        .unwrap_or_else(|| panic!("unexpected output header: {header}"));
    let path = Path::new(path_str);
    let answer_dir = job_dir(&fx.work_dir, STAGE, &answer.record.id).unwrap();
    let answer_dir = std::path::absolute(&answer_dir).unwrap_or(answer_dir);
    assert!(
        path.starts_with(&answer_dir),
        "{path_str} vs {}",
        answer_dir.display()
    );
    assert!(path.exists(), "log path does not exist: {path_str}");
    assert!(text.contains("distinctive-alpha"), "{text}");
    assert!(text.contains("distinctive-beta"), "{text}");
    assert!(text.contains("distinctive-gamma"), "{text}");
}

#[test]
fn a_pipeline_error_and_a_job_detail_reach_the_terminal_without_escapes() {
    let fx = fixture();
    fx.request("r1");
    let mut failed = fx.job(OLD_JOB, JobState::Failed, &["r1"]);
    failed.detail = Some("detail \u{1b}]52;c;aGk=\u{7} end".to_string());
    save_current(&fx.work_dir, &failed).unwrap();
    let mut stored = result(&failed, vec![failed_outcome("acceptance-0", "boom", None)]);
    stored.error = Some("error \u{1b}[8m end".to_string());
    save_result(&fx.work_dir, STAGE, &stored).unwrap();

    let (_, text) = fx.call(Duration::ZERO, false, "r9");

    assert!(
        text.contains("detail ") && text.contains("error "),
        "{text}"
    );
    assert!(!text.contains('\u{1b}'), "{text:?}");
}
